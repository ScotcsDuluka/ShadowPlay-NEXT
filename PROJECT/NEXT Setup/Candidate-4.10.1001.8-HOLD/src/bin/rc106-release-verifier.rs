use next_rust_setup::{dynamic_catalog::{Package,Feed},split_release::{dynamic_role,check_layout}};
use sha2::{Digest,Sha256};
use serde_json::{Value,json};
use std::{fs,path::{Path,PathBuf}};
fn hash(bytes:&[u8])->String{format!("{:x}",Sha256::digest(bytes))}
fn main()->Result<(),Box<dyn std::error::Error>>{
 let mut args=std::env::args_os().skip(1);
 let root=PathBuf::from(args.next().ok_or("candidate root")?);
 let inputs=root.join("unsigned-release");
 let read=|n:&str|->Result<Value,Box<dyn std::error::Error>>{Ok(serde_json::from_slice(&fs::read(inputs.join(n))?)?)};
 let doc=read("roles.UNSIGNED.json")?;let fp=doc["runtime_fingerprint"].as_str().ok_or("runtime fingerprint")?;
 let mut roles=Vec::new();
 for (role,count) in [("launcher",304),("runtime",139),("build",719)]{
  let mut v=doc[role].clone();
  if v["download_url"].is_null(){v["download_url"]=json!("https://drive.usercontent.google.com/download?id=RC106_OFFLINE_ONLY&export=download")}
  let package:Package=serde_json::from_value(v)?;
  let archive=Path::new(doc["source_paths"][role].as_str().ok_or("archive path")?);
  let entries=dynamic_role(archive,&package,fp,None)?;
  assert_eq!(entries.len(),count);println!("PASS {role} {count} files SHA {}",package.sha256);roles.push(entries);
 }
 let mut base=roles[0].clone();base.extend_from_slice(&roles[1]);check_layout(&base,&roles[2],fp)?;
 base.sort_by(|a,b|a.path.cmp(&b.path));
 assert_eq!(json!(base),read("global-receipt.fixture-input.json")?["manifest"]["entries"]);
 assert_eq!(json!(roles[2]),read("build-receipt.fixture-input.json")?["manifest"]["entries"]);
 let setup=fs::read(root.join("candidate/NEXT Setup.exe"))?;
 println!("PASS verified RC106 actual archive role inventory 1162 entries, exact manifest receipts; Setup SHA {}",hash(&setup));
 if let Some(feed)=args.next(){let envelope=args.next().ok_or("catalog path")?;let feed=Feed::parse(&fs::read(feed)?,&hash(&setup),setup.len()as u64,None)?;feed.authenticate()?;feed.verify(&fs::read(envelope)?)?;println!("PASS native Rust production signature and exact Setup pin");}
 Ok(())
}