//! Intel-only endpoint polling. COM and WASAPI objects never leave their owner.
//! The session still validates and timestamps every original device packet.
use duluka_audio::{Fault,Input,Source,Wasapi,Track};
use std::{sync::mpsc,thread,time::Duration};
type Status=Result<(),Fault>;
pub(super) struct Endpoint {
    data:mpsc::Receiver<Input>,
    stop:Option<mpsc::Sender<()>>,
    handle:Option<thread::JoinHandle<Status>>,
}
impl Source for Endpoint {
    fn open(track:Track,id:&str)->Result<Self,Fault> {
        let id=id.to_owned();
        let (tx,data)=mpsc::sync_channel(64);
        let (stop,cancel)=mpsc::channel();
        let (init,ready)=mpsc::sync_channel(1);
        let handle=thread::Builder::new().name(format!("QSV {track:?}")).spawn(move||{
            let mut src=Wasapi::open(track,&id)?;
            init.send(()).map_err(|_|Fault::Stopped)?;
            let result=(||->Status {
                loop {
                    if !matches!(cancel.try_recv(),Err(mpsc::TryRecvError::Empty)){break}
                    if let Some(p)=src.read()? {
                        tx.try_send(p).map_err(|_|Fault::Gap)?;
                    } else if !matches!(cancel.recv_timeout(Duration::from_millis(2)),Err(mpsc::RecvTimeoutError::Timeout)){break}
                }
                Ok(())
            })();
            result.and(src.stop())
        }).map_err(|_|Fault::DeviceLost)?;
        let mut out=Self{data,stop:Some(stop),handle:Some(handle)};
        if ready.recv().is_err(){return Err(out.stop().err().unwrap_or(Fault::DeviceLost))}
        Ok(out)
    }
    fn read(&mut self)->Result<Option<Input>,Fault>{
        match self.data.try_recv(){
            Ok(v)=>Ok(Some(v)),
            Err(mpsc::TryRecvError::Empty)=>Ok(None),
            Err(mpsc::TryRecvError::Disconnected)=>Err(self.stop().err().unwrap_or(Fault::DeviceLost)),
        }
    }
    fn stop(&mut self)->Status{
        if let Some(tx)=self.stop.take(){let _=tx.send(());}
        if let Some(h)=self.handle.take(){return h.join().map_err(|_|Fault::DeviceLost)?;}
        Ok(())
    }
}
impl Drop for Endpoint {fn drop(&mut self){let _=self.stop();}}
