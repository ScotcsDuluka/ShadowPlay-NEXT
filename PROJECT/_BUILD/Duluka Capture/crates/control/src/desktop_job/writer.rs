// The same TimedMux owns interleaving and finalization. Only the Intel
// manual job moves its construction and all COM calls to one bounded lane.
use super::*;
use duluka_audio::Block;
use duluka_media::TimedResult;

enum Item { Video(TimedPacket), Audio(Block), Barrier(mpsc::SyncSender<()>), Finish(u64) }
pub(super) struct Lane {
    tx: Option<mpsc::SyncSender<Item>>,
    worker: Option<thread::JoinHandle<Result<TimedResult>>>,
}
impl Drop for Lane {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(worker)=self.worker.take(){let _=worker.join();}
    }
}
impl Lane {
    fn send(&self,item:Item)->Result<()> {
        self.tx.as_ref().ok_or("mux closed")?.send(item).map_err(|_|"mux worker failed".into())
    }
    fn join(&mut self)->Result<TimedResult> {
        self.tx.take();
        self.worker.take().ok_or("missing mux worker")?.join().map_err(|_|"mux worker panic")?
    }
}
pub(super) enum Writer { Direct(TimedMux), Queued(Lane) }
impl Writer {
    pub(super) fn new<F>(queued:bool,create:F)->Result<Self>
    where F:FnOnce()->Result<TimedMux>+Send+'static {
        if !queued {return create().map(Self::Direct)}
        let (tx,rx)=mpsc::sync_channel(32);
        let (ready,wait)=mpsc::sync_channel(1);
        let worker=thread::Builder::new().name("QSV MP4".into()).spawn(move||{
            let mut mux=create()?;
            let mut tracks=[Advance::configured("DULUKA_QSV_SYSTEM_ADVANCE_MS")?,
                            Advance::configured("DULUKA_QSV_MIC_ADVANCE_MS")?];
            ready.send(()).map_err(|_|"start cancelled")?;
            while let Ok(item)=rx.recv(){
                match item {
                    Item::Video(p)=>mux.push_video(p).map_err(err)?,
                    Item::Audio(b)=>{
                        let lane=&mut tracks[b.track as usize];
                        lane.push(b)?;
                        while let Some(b)=lane.take(false){mux.push_audio(b).map_err(err)?}
                    }
                    Item::Barrier(done)=>{
                        for lane in &mut tracks {
                            while let Some(b)=lane.take(true){mux.push_audio(b).map_err(err)?}
                        }
                        done.send(()).map_err(|_|"drain cancelled")?;
                    }
                    Item::Finish(end)=>return mux.finish(end,false).map_err(err),
                }
            }
            Err("mux abandoned".into())
        }).map_err(err)?;
        let mut lane=Lane{tx:Some(tx),worker:Some(worker)};
        if wait.recv().is_err(){return Err(lane.join().err().unwrap_or("mux startup".into()))}
        Ok(Self::Queued(lane))
    }
    pub(super) fn push_audio(&mut self,b:Block)->Result<()> {
        match self {Self::Direct(m)=>m.push_audio(b).map_err(err),Self::Queued(q)=>q.send(Item::Audio(b))}
    }
    pub(super) fn push_video(&mut self,p:TimedPacket)->Result<()> {
        match self {Self::Direct(m)=>m.push_video(p).map_err(err),Self::Queued(q)=>q.send(Item::Video(p))}
    }
    pub(super) fn flush(&mut self)->Result<()> {
        if let Self::Queued(q)=self {
            let (tx,rx)=mpsc::sync_channel(1);
            q.send(Item::Barrier(tx))?;
            rx.recv().map_err(|_|"mux drain failed")?;
        }
        Ok(())
    }
    pub(super) fn finish(self,end:u64)->Result<TimedResult> {
        match self {
            Self::Direct(m)=>m.finish(end,false).map_err(err),
            Self::Queued(mut q)=>{q.send(Item::Finish(end))?;q.join()}
        }
    }
}

// Optional per-setup calibration, in whole ms. Leave device clocks and
// block boundaries intact. Move PCM within each track, never across tracks.
struct Advance {
    samples: usize,
    available: usize,
    queue: std::collections::VecDeque<Block>,
}
impl Advance {
    fn configured(key:&str)->Result<Self> {
        let ms = match std::env::var(key) {
            Err(std::env::VarError::NotPresent)=>0,
            Ok(s)=>s.parse::<usize>().map_err(|_|"invalid QSV audio advance")?,
            _=>return Err("invalid QSV audio advance".into()),
        };
        if ms>150 {return Err("QSV audio advance exceeds 150 ms".into())}
        Ok(Self{samples:ms*(duluka_audio::RATE as usize/1000),available:0,queue:Default::default()})
    }
    fn push(&mut self,b:Block)->Result<()> {
        if b.channels==0 || b.samples.is_empty() || b.samples.len()%b.channels as usize!=0 {
            return Err("invalid audio shape".into());
        }
        if self.queue.back().is_some_and(|old|old.track!=b.track || old.channels!=b.channels || old.end_100ns!=b.start_100ns){
            return Err("non-contiguous QSV audio".into())
        }
        self.available+=b.samples.len();
        self.queue.push_back(b);
        Ok(())
    }
    fn take(&mut self,end:bool)->Option<Block>{
        let front=self.queue.front()?;
        let skip=self.samples*front.channels as usize;
        let n=front.samples.len();
        if !end && self.available<n+skip {return None}
        let mut b=self.queue.pop_front()?;
        self.available-=n;
        if skip!=0 {
            // Previous output only read the future blocks. Their PCM is still intact.
            let keep=n.saturating_sub(skip);
            if keep!=0 {b.samples.copy_within(skip..,0);}
            let mut at=keep;
            let mut offset=skip.saturating_sub(n);
            for next in &self.queue {
                if offset>=next.samples.len(){offset-=next.samples.len();continue}
                let count=(n-at).min(next.samples.len()-offset);
                b.samples[at..at+count].copy_from_slice(&next.samples[offset..offset+count]);
                at+=count;
                offset=0;
                if at==n {break}
            }
            // No recording beyond Stop. The advanced tail is silence.
            b.samples[at..].fill(0);
        }
        Some(b)
    }
}
#[cfg(test)]
mod calibration_tests {
    use super::*;
    fn pcm(start:u64,frames:usize)->Block {
        Block{track:Track::System,channels:2,start_100ns:start,end_100ns:start+frames as u64,
            padding_frames:0,samples:(start..start+frames as u64).flat_map(|i|[i as i16,-(i as i16)]).collect()}
    }
    #[test]
    fn advance_keeps_stereo_and_timeline_across_unequal_blocks(){
        for samples in [0,1,3,5,12] {
            let mut a=Advance{samples,available:0,queue:Default::default()};
            let mut out=Vec::new();
            for (start,n) in [(0,3),(3,1),(4,6)] {
                a.push(pcm(start,n)).unwrap();
                while let Some(b)=a.take(false){out.push(b)}
            }
            while let Some(b)=a.take(true){out.push(b)}
            assert_eq!(out.iter().map(|b|b.start_100ns).collect::<Vec<_>>(),[0,3,4]);
            let mut expected=pcm(0,10).samples;
            expected.drain(..(samples*2).min(20));expected.resize(20,0);
            assert_eq!(out.into_iter().flat_map(|b|b.samples).collect::<Vec<_>>(),expected);
        }
    }
}
