//! Reconcile an interrupted sequence of non-replacing renames. Every observed
//! file, directory and absence must agree with exactly one prefix of the plan.
//! Reversing a move returns to the preceding prefix, so a second crash during
//! rollback needs no guess about whether a pending rename already happened.
use super::{evidence::open_single, fail, no_links, w, Entry, BASE, BUILD, OWNER, R};
use crate::component_package::{canonical_path, PRODUCT_MOVES};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

// The empty key represents a present root directory. An empty map means
// absent, which is different from an existing, empty install destination.
#[derive(Clone, PartialEq, Eq)]
enum Node {
    Directory,
    File(u64, String),
}
type Tree = BTreeMap<String, Node>;

fn directory() -> Tree {
    Tree::from([(String::new(), Node::Directory)])
}

fn tree(entries: Vec<Entry>, existed: bool) -> R<Tree> {
    if !existed && !entries.is_empty() {
        return Err(fail("Missing predecessor directory"));
    }
    let mut out = if existed { directory() } else { Tree::new() };
    for e in entries {
        if !matches!(
            e.path.as_str(),
            BASE | BUILD | OWNER | w::GLOBAL_PROOF | w::BUILD_FILE
        ) {
            canonical_path(&e.path)?;
        }
        let mut name = e.path.as_str();
        while let Some((parent, _)) = name.rsplit_once('/') {
            if out.entry(parent.to_owned()).or_insert(Node::Directory) != &Node::Directory {
                return Err(fail("File shadows an expected recovery directory"));
            }
            name = parent;
        }
        if out.insert(e.path, Node::File(e.size, e.sha256)).is_some() {
            return Err(fail("Duplicate recovery path"));
        }
    }
    Ok(out)
}

fn inside(path: &str, partition: &str) -> bool {
    partition.is_empty()
        || path == partition
        || path
            .strip_prefix(partition)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn subset(tree: &Tree, names: &[&str]) -> Tree {
    let mut out = directory();
    for (path, node) in tree {
        if names.iter().any(|name| inside(path, name)) {
            out.insert(path.clone(), node.clone());
            // The helper is moved as a file. Its parent is shared with
            // Launcher, so staging and backup each keep a separate parent.
            if let Some((parent, _)) = path.rsplit_once('/') {
                out.insert(parent.to_owned(), Node::Directory);
            }
        }
    }
    out
}

#[derive(Clone, PartialEq, Eq)]
struct Images {
    root: Tree,
    stage: Tree,
    backup: Tree,
}

#[derive(Clone, Copy)]
enum Move {
    Backup(&'static str),
    Promote(&'static str),
}

impl Images {
    fn apply(&mut self, step: Move) -> R<()> {
        let (from, to, name) = match step {
            Move::Backup(name) => (&mut self.root, &mut self.backup, name),
            Move::Promote(name) => (&mut self.stage, &mut self.root, name),
        };
        if !from.contains_key(name) || to.contains_key(name) {
            return Err(fail("Transaction partition missing or occupied"));
        }
        if !name.is_empty() {
            let parent = name.rsplit_once('/').map_or("", |p| p.0);
            if to.get(parent) != Some(&Node::Directory) {
                return Err(fail("Transaction partition parent absent"));
            }
        }
        let keys: Vec<_> = from.keys().filter(|p| inside(p, name)).cloned().collect();
        for key in keys {
            let value = from.remove(&key).ok_or("Missing partition member")?;
            if to.insert(key, value).is_some() {
                return Err(fail("Partition move would replace an existing member"));
            }
        }
        Ok(())
    }
}

pub(super) struct Layout {
    initial: Images,
    steps: Vec<Move>,
}

impl Layout {
    /// Both inventories come from Evidence::verify, including all sidecars.
    /// No data from a journal is interpreted as a rename source or destination.
    pub(super) fn new(
        old: Vec<Entry>,
        target: Vec<Entry>,
        existed: bool,
        full: bool,
        runtime: bool,
        build: bool,
    ) -> R<Self> {
        let fresh = old.is_empty();
        let root = tree(old, existed)?;
        let target = tree(target, true)?;
        let old_build = root.contains_key(BUILD);
        let next_build = target.contains_key(BUILD);
        if fresh && (!full || !runtime || build != next_build) {
            return Err(fail(
                "Fresh recovery requires both Global roles and matching Build inventory",
            ));
        }
        if (!full && !runtime && !build) || (build && !next_build) || (old_build && !next_build) {
            return Err(fail("Inconsistent recovery roles"));
        }
        if !target.contains_key(w::GLOBAL_PROOF)
            || !target.contains_key(w::BUILD_FILE)
            || root.get(w::BUILD_FILE) == target.get(w::BUILD_FILE)
        {
            return Err(fail("Missing or reused target identity"));
        }
        let mut steps = Vec::new();
        let (stage, backup) = if full {
            // A full move may also reuse unselected local roles. Receipt
            // bytes can change, but every reused payload must remain exact.
            if (!runtime && subset(&root, &["Runtime"]) != subset(&target, &["Runtime"]))
                || (!build && subset(&root, PRODUCT_MOVES) != subset(&target, PRODUCT_MOVES))
            {
                return Err(fail("Unselected role changed in full transaction"));
            }
            if existed {
                steps.push(Move::Backup(""));
            }
            steps.push(Move::Promote(""));
            (target.clone(), Tree::new())
        } else {
            let mut retired = vec![w::BUILD_FILE, BASE];
            let mut promoted = vec![BASE];
            if root.contains_key(super::DISPLAY) { retired.push(super::DISPLAY); }
            if target.contains_key(super::DISPLAY) { promoted.push(super::DISPLAY); }
            if next_build {
                promoted.push(BUILD);
            }
            promoted.push(w::GLOBAL_PROOF);
            if root.contains_key(w::GLOBAL_PROOF) {
                retired.push(w::GLOBAL_PROOF);
            }
            if old_build {
                retired.push(BUILD);
            }
            if runtime {
                retired.push("Runtime");
                promoted.push("Runtime");
            }
            let mut backup = directory();
            if build {
                if old_build {
                    retired.extend_from_slice(PRODUCT_MOVES);
                    backup.insert("NEXT Container".to_owned(), Node::Directory);
                }
                promoted.extend_from_slice(PRODUCT_MOVES);
            }
            // Retire the predecessor's identity first, publish the target's
            // sealed identity last. Reverse order does the same for rollback.
            promoted.push(w::BUILD_FILE);
            let stage = subset(&target, &promoted);
            steps.extend(retired.into_iter().map(Move::Backup));
            steps.extend(promoted.into_iter().map(Move::Promote));
            (stage, backup)
        };
        let initial = Images {
            root,
            stage,
            backup,
        };
        let mut complete = initial.clone();
        for &step in &steps {
            complete.apply(step)?;
        }
        if complete.root != target {
            return Err(fail(
                "Selected partitions cannot reproduce exact signed target",
            ));
        }
        Ok(Self { initial, steps })
    }

    pub(super) fn len(&self) -> usize {
        self.steps.len()
    }

    pub(super) fn step(
        &self,
        root: &Path,
        tx: &Path,
        i: usize,
    ) -> (PathBuf, PathBuf, &'static str) {
        let (mut from, mut to, name, action) = match self.steps[i] {
            Move::Backup(s) => (root.to_owned(), tx.join("previous-image"), s, "backup"),
            Move::Promote(s) => (tx.join("image"), root.to_owned(), s, "promote"),
        };
        if !name.is_empty() {
            let rel = name.replace('/', "\\");
            from.push(&rel);
            to.push(&rel);
        }
        (from, to, action)
    }

    pub(super) fn inspect(&self, root: &Path, tx: &Path, protect: bool) -> R<usize> {
        #[cfg(not(test))]
        if !protect {
            return Err(fail("Unprotected recovery inventory disabled"));
        }
        no_links(tx)?;
        if protect {
            w::production_root(root)?;
            w::protected(tx, false)?;
        }
        let observed = Images {
            root: self.scan(root, protect)?,
            stage: self.scan(&tx.join("image"), protect)?,
            backup: self.scan(&tx.join("previous-image"), protect)?,
        };
        let mut expected = self.initial.clone();
        let mut found = None;
        for prefix in 0..=self.len() {
            if expected == observed && found.replace(prefix).is_some() {
                return Err(fail("Ambiguous recovery state"));
            }
            if let Some(&step) = self.steps.get(prefix) {
                expected.apply(step)?;
            }
        }
        found.ok_or_else(|| fail("Images differ from every authorized transaction prefix"))
    }

    fn scan(&self, dir: &Path, protect: bool) -> R<Tree> {
        no_links(dir)?;
        match fs::symlink_metadata(dir) {
            Ok(m) if m.is_dir() => (),
            Ok(_) => return Err(fail("Invalid image directory")),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Tree::new()),
            Err(e) => return Err(e.into()),
        }
        let mut out = directory();
        let mut pending = vec![dir.to_owned()];
        while let Some(at) = pending.pop() {
            no_links(&at)?;
            super::evidence::reject_streams(&at, true)?;
            if protect {
                w::protected(&at, false)?;
            }
            for child in fs::read_dir(&at)? {
                let p = child?.path();
                no_links(&p)?;
                let rel = p
                    .strip_prefix(dir)?
                    .to_str()
                    .ok_or("Non-Unicode recovery path")?
                    .replace('\\', "/");
                // Bound traversal and hashing by the two signed inventories.
                let allowed = [self.initial.root.get(&rel), self.initial.stage.get(&rel)];
                let node = if fs::symlink_metadata(&p)?.is_dir() {
                    if !allowed.contains(&Some(&Node::Directory)) {
                        return Err(fail("Foreign or misspelled recovery directory"));
                    }
                    pending.push(p);
                    Node::Directory
                } else {
                    let file = open_single(&p)?;
                    let len = file.metadata()?.len();
                    if !allowed
                        .iter()
                        .any(|v| matches!(v, Some(Node::File(n, _)) if *n == len))
                    {
                        return Err(fail("Foreign or resized recovery file"));
                    }
                    if protect {
                        w::protected(&p, matches!(rel.as_str(), w::BUILD_FILE | w::GLOBAL_PROOF))?;
                    }
                    let mut hash = Sha256::new();
                    if io::copy(&mut file.take(len + 1), &mut hash)? != len {
                        return Err(fail("Recovery file changed during verification"));
                    }
                    Node::File(len, format!("{:x}", hash.finalize()))
                };
                if out.insert(rel, node).is_some() {
                    return Err(fail("Duplicate observed recovery member"));
                }
            }
        }
        Ok(out)
    }
}
