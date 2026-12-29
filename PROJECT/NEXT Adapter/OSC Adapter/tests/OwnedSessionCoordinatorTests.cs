using System.Diagnostics;
using System.Text.Json;
using NvidiaOscAdapterHost;
static void Check(bool okay,string what){if(!okay)throw new Exception(what);}
static OwnedFrameOffer F(OwnedSessionLease l,ulong g,ulong s,DeviceLuid a,bool v=true,uint w=4)
 =>new(l.SessionId,g,s,w,4,a,v);
static void StateMachine(){
 var time=new ManualTime();var c=new OwnedSessionCoordinator(time,TimeSpan.FromSeconds(2));var gpu=new DeviceLuid(19,0);
 var metadata=OntologySnapshot.Parse("{\"schemaVersion\":1,\"generation\":1,\"foregroundGame\":null,\"hookReady\":false,\"renderMode\":\"desktop\"}");
 Check(c.ObserveOntology(metadata)&&!c.ObserveOntology(metadata)&&c.Status.Phase==OwnedSessionPhase.Idle,"ontology not authorization");
 var l=c.BeginOwned(gpu);var invalid=new OwnedSessionLease(l.SessionId,Guid.NewGuid());
 Check(!c.Offer(invalid,F(l,1,1,gpu))&&!c.Offer(l,F(l,1,1,new(20,0))),"wrong capability and adapter");
 Check(!c.AcknowledgePresent(l,1,1,true),"ack before offer");
 Check(c.Offer(l,F(l,1,1,gpu))&&c.Status.Phase==OwnedSessionPhase.AwaitConsumer,"host offer");
 Check(!c.Offer(l,F(l,1,2,gpu)),"no overwrite outstanding");
 Check(!c.ConfirmConsumerBound(l,1,gpu,8,4),"wrong dimensions");
 Check(c.ConfirmConsumerBound(l,1,gpu,4,4)&&!c.Status.QualifiedOwnedFrame,"bind not ready");
 Check(!c.AcknowledgePresent(l,1,2,true),"wrong ack");
 Check(c.AcknowledgePresent(l,1,1,true)&&c.Status.QualifiedOwnedFrame&&c.Status.RenderMode=="desktop","ready without mode switch");
 Check(c.Offer(l,F(l,1,2,gpu))&&c.Hide(l),"hide pending");
 Check(c.AcknowledgePresent(l,1,2,true)&&!c.Status.QualifiedOwnedFrame&&c.Status.Phase==OwnedSessionPhase.Suspended,"hidden ack not ready");
 Check(c.Offer(l,F(l,1,3,gpu))&&c.AcknowledgePresent(l,1,3,true),"fresh visible");
 Check(!c.Offer(l,F(l,1,4,gpu,w:8)),"resize needs generation");
 Check(c.Offer(l,F(l,2,1,gpu,w:8))&&!c.Status.QualifiedOwnedFrame,"resize resets");
 Check(!c.ConfirmConsumerBound(l,1,gpu,4,4)&&c.ConfirmConsumerBound(l,2,gpu,8,4),"rebind new generation");
 Check(!c.AcknowledgePresent(l,1,3,true)&&c.AcknowledgePresent(l,2,1,true),"stale rejection");
 Check(c.Offer(l,F(l,2,2,gpu,w:8)),"pending frame");
 time.Advance(TimeSpan.FromSeconds(3));Check(c.ExpireIfDue()&&!c.Status.QualifiedOwnedFrame,"timeout");
 Check(!c.Offer(l,F(l,2,3,gpu,w:8))&&!c.AcknowledgePresent(l,2,2,true),"expired callbacks refused");
 Check(c.Stop(l)&&c.Status.Phase==OwnedSessionPhase.Idle,"stop expired");
 var l2=c.BeginOwned(gpu);Check(l2!=l&&!c.Offer(l,F(l,1,1,gpu)),"new capability");
 Check(c.Disconnect(l2)&&!c.Offer(l2,F(l2,1,1,gpu))&&c.Stop(l2),"disconnect invalidates");
 Console.WriteLine("PASS 20 session checks; Desktop unchanged.");
}
static void OntologyIsNotAuthorization(){
 const string snapshot="{\"schemaVersion\":1,\"generation\":7,\"foregroundGame\":{\"status\":\"matched\",\"pid\":42,\"gameId\":\"example.game\",\"displayName\":\"Example\",\"catalogVersion\":\"1.0.0\",\"renderApis\":[\"d3d11\"],\"attachmentAuthorized\":false,\"renderApiConfirmed\":false,\"identityVerified\":false},\"hookReady\":false,\"renderMode\":\"desktop\"}";
 var coordinator=new OwnedSessionCoordinator();
 Check(coordinator.ObserveOntology(OntologySnapshot.Parse(snapshot))&&coordinator.Status.Phase==OwnedSessionPhase.Idle&&!coordinator.Status.QualifiedOwnedFrame,"matched catalog metadata authorized attachment");
 foreach(var field in new[]{"\"attachmentAuthorized\":true","\"renderApiConfirmed\":true","\"identityVerified\":true"}){
  var unauthorized=snapshot.Replace(field.Replace(":true",":false",StringComparison.Ordinal),field,StringComparison.Ordinal);
  bool rejected=false;try{OntologySnapshot.Parse(unauthorized);}catch(FormatException){rejected=true;}
  Check(rejected,"Ontology authorization claim was accepted: "+field);
 }
 bool hookReadyRejected=false;
 try{OntologySnapshot.Parse(snapshot.Replace("\"hookReady\":false","\"hookReady\":true",StringComparison.Ordinal));}
 catch(FormatException){hookReadyRejected=true;}
 Check(hookReadyRejected,"Ontology hookReady claim was accepted");
 Console.WriteLine("PASS: matched Ontology metadata cannot authorize or qualify an owned session.");
}
static async Task RealOwnedFixture(string exe){
 if(Path.GetFileName(exe)!="next_host_frame_publisher_ipc_check.exe"||!File.Exists(exe))throw new ArgumentException("Expected test-owned fixture");
 using var cts=new CancellationTokenSource(TimeSpan.FromSeconds(20));var c=new OwnedSessionCoordinator();
 using var p=new Process{StartInfo=new ProcessStartInfo(exe){UseShellExecute=false,CreateNoWindow=true,RedirectStandardInput=true,RedirectStandardOutput=true,RedirectStandardError=true}};
 p.StartInfo.ArgumentList.Add("--adapter-session");Check(p.Start(),"launch owned fixture");
 var err=p.StandardError.ReadToEndAsync(cts.Token);OwnedSessionLease l=default;int events=0;
 try{
  while(await p.StandardOutput.ReadLineAsync(cts.Token) is { } line){
   if(!line.StartsWith('{')){Console.WriteLine(line);continue;}using var doc=JsonDocument.Parse(line);var v=doc.RootElement;
   var kind=v.GetProperty("kind").GetString();
   if(kind=="adapter"){Check(events==0,"handshake once");l=c.BeginOwned(new(v.GetProperty("low").GetUInt32(),v.GetProperty("high").GetInt32()));await p.StandardInput.WriteLineAsync(l.SessionId.ToString("D"));await p.StandardInput.FlushAsync(cts.Token);events++;continue;}
   Check(v.GetProperty("sessionId").GetGuid()==l.SessionId,"session id");var g=v.GetProperty("generation").GetUInt64();
   if(kind=="host-offer"){Check(c.Offer(l,new(l.SessionId,g,v.GetProperty("sequence").GetUInt64(),v.GetProperty("width").GetUInt32(),v.GetProperty("height").GetUInt32(),new(v.GetProperty("low").GetUInt32(),v.GetProperty("high").GetInt32()),v.GetProperty("visible").GetBoolean()))&&!c.Status.QualifiedOwnedFrame,"real host offer");events++;}
   else if(kind=="consumer-bound"){Check(c.ConfirmConsumerBound(l,g,new(v.GetProperty("low").GetUInt32(),v.GetProperty("high").GetInt32()),v.GetProperty("width").GetUInt32(),v.GetProperty("height").GetUInt32()),"actual owned consumer bound");events++;}
   else if(kind=="present-ack"){Check(c.AcknowledgePresent(l,g,v.GetProperty("sequence").GetUInt64(),v.GetProperty("drawn").GetBoolean())&&c.Status.QualifiedOwnedFrame,"real present ack");events++;}
   else throw new Exception("unknown trace event");
  }
  await p.WaitForExitAsync(cts.Token);Check(p.ExitCode==0&&events==4&&c.Status.QualifiedOwnedFrame&&c.Status.RenderMode=="desktop","full chain");
  Check(c.Stop(l)&&c.Status.Phase==OwnedSessionPhase.Idle,"stop");
  Console.WriteLine("PASS actual Adapter coordinator -> Host lane -> independent owned Hook consumer -> exact acknowledged frame");
 }finally{if(!p.HasExited){try{p.Kill(entireProcessTree:true);}catch{}}var e=await err;if(!string.IsNullOrWhiteSpace(e))Console.WriteLine(e);}
}
StateMachine();OntologyIsNotAuthorization();if(args.Length==2&&args[0]=="--fixture")await RealOwnedFixture(args[1]);else if(args.Length!=0)throw new ArgumentException("Test-only arguments");
sealed class ManualTime:TimeProvider{DateTimeOffset now=DateTimeOffset.UnixEpoch;public override DateTimeOffset GetUtcNow()=>now;public void Advance(TimeSpan d)=>now+=d;}
