using System.Diagnostics;
namespace NvidiaOscAdapterHost;

// The adapter only coordinates a cooperative owned application. Ontology is
// read-only discovery metadata; a matching game name/PID/API hint is not
// authorization to attach, open a process, or switch the visible UI.
internal enum OwnedSessionPhase { Idle, AwaitHost, AwaitConsumer, AwaitFirstFrame, Ready, Suspended }
internal readonly record struct DeviceLuid(uint LowPart,int HighPart);
internal readonly record struct OwnedFrameOffer(Guid SessionId,ulong Generation,ulong Sequence,
    uint Width,uint Height,DeviceLuid Adapter,bool Visible);
internal readonly record struct OwnedSessionStatus(Guid SessionId,OwnedSessionPhase Phase,
    ulong Generation,ulong Sequence,bool QualifiedOwnedFrame,string RenderMode,string Reason);
internal readonly record struct OwnedSessionLease(Guid SessionId,Guid Capability);

/// <summary>
/// In-process, metadata-only session controller; caller must be an explicitly
/// authorized cooperative test/owned application. The frame handle is transferred
/// out-of-band by the trusted owner; this class never enumerates or opens a process.
/// RenderMode remains Desktop until a separate, later mode-switch controller.
/// </summary>
internal sealed class OwnedSessionCoordinator
{
    readonly object gate=new();
    readonly TimeProvider clock;
    readonly TimeSpan timeout;
    OwnedSessionLease lease;
    DeviceLuid expectedAdapter;
    OwnedFrameOffer? offer;
    ulong boundGeneration;
    bool outstanding,qualified;
    DateTimeOffset? deadline;
    OwnedSessionPhase phase=OwnedSessionPhase.Idle;
    string reason="idle";
    OntologyState ontology=new();

    internal OwnedSessionCoordinator(TimeProvider? timeProvider=null,TimeSpan? sessionTimeout=null)
    {
        clock=timeProvider??TimeProvider.System;
        timeout=sessionTimeout??TimeSpan.FromSeconds(5);
        if(timeout<=TimeSpan.Zero||timeout>TimeSpan.FromSeconds(30))throw new ArgumentOutOfRangeException(nameof(sessionTimeout));
    }
    internal OwnedSessionStatus Status { get { lock(gate)return new(lease.SessionId,phase,offer?.Generation??0,offer?.Sequence??0,qualified,"desktop",reason); } }
    internal DateTimeOffset? Deadline { get { lock(gate)return deadline; } }

    // Only this explicit local call starts a controlled session.
    internal OwnedSessionLease BeginOwned(DeviceLuid adapter)
    {
        lock(gate){
            if(phase!=OwnedSessionPhase.Idle)throw new InvalidOperationException("An owned session already exists");
            lease=new(Guid.NewGuid(),Guid.NewGuid());expectedAdapter=adapter;disconnected=false;
            offer=null;boundGeneration=0;outstanding=false;qualified=false;
            phase=OwnedSessionPhase.AwaitHost;reason="await-host";Arm();return lease;
        }
    }
    internal bool ObserveOntology(OntologySnapshot snapshot)
    {
        lock(gate) return ontology.Accept(snapshot);
    }
    internal void ClearOntology(){lock(gate)ontology.Disconnect();}

    // The generation/sequence pair identifies the exact immutable outstanding
    // pixels. Producer must not overwrite its one outstanding frame before ack.
    // A new generation always requires consumer binding and a fresh proven Present.
    internal bool Offer(OwnedSessionLease claimant,OwnedFrameOffer frame)
    {
        lock(gate){
            if(!Owns(claimant)||frame.SessionId!=lease.SessionId||frame.Generation==0||frame.Sequence==0||
               frame.Width==0||frame.Height==0||(ulong)frame.Width*frame.Height>64UL*1024*1024/4||
               frame.Adapter!=expectedAdapter)return false;
            if(offer is { } old){
                if(frame.Generation<old.Generation||frame.Generation==old.Generation&&frame.Sequence<=old.Sequence)return false;
                if(outstanding)return false; // no stale metadata or overwritten frame
                if(frame.Generation==old.Generation&&(frame.Width!=old.Width||frame.Height!=old.Height))return false;
            }
            var sameGeneration=offer?.Generation==frame.Generation;
            offer=frame;
            if(!sameGeneration){boundGeneration=0;qualified=false;}
            if(!frame.Visible){outstanding=false;qualified=false;phase=OwnedSessionPhase.Suspended;reason="hidden";deadline=null;return true;}
            outstanding=true;
            if(boundGeneration!=frame.Generation){qualified=false;phase=OwnedSessionPhase.AwaitConsumer;reason="await-consumer";}
            else if(!qualified){phase=OwnedSessionPhase.AwaitFirstFrame;reason="await-present";}
            // An already qualified frame stays qualified while awaiting the
            // next exact acknowledgement, unless the generation or visibility changed.
            Arm();return true;
        }
    }
    internal bool ConfirmConsumerBound(OwnedSessionLease claimant,ulong generation,DeviceLuid adapter,uint width,uint height)
    {
        lock(gate){
            if(!Owns(claimant)||offer is not { } frame||!frame.Visible||!outstanding||
               generation!=frame.Generation||adapter!=expectedAdapter||width!=frame.Width||height!=frame.Height||
               phase!=OwnedSessionPhase.AwaitConsumer)return false;
            boundGeneration=generation;qualified=false;phase=OwnedSessionPhase.AwaitFirstFrame;reason="await-present";Arm();return true;
        }
    }
    internal bool AcknowledgePresent(OwnedSessionLease claimant,ulong generation,ulong sequence,bool drawn)
    {
        lock(gate){
            if(!Owns(claimant)||offer is not { } frame||!outstanding||boundGeneration!=generation||
               frame.Generation!=generation||frame.Sequence!=sequence)return false;
            outstanding=false;qualified=frame.Visible&&drawn;
            phase=qualified?OwnedSessionPhase.Ready:OwnedSessionPhase.Suspended;
            reason=qualified?"owned-frame-proven":frame.Visible?"present-not-proven":"hidden";
            deadline=null;return true;
        }
    }
    // A hide must invalidate readiness immediately, even with an outstanding
    // frame. The matching acknowledgement can still release its slot, but
    // cannot make the hidden surface ready again.
    internal bool Hide(OwnedSessionLease claimant)
    {
        lock(gate){
            if(!Owns(claimant))return false;
            if(offer is { } frame)offer=frame with {Visible=false};
            qualified=false;phase=OwnedSessionPhase.Suspended;reason="hidden";
            if(!outstanding)deadline=null;return true;
        }
    }
    internal bool Disconnect(OwnedSessionLease claimant)
    {
        lock(gate){
            if(!Owns(claimant))return false;
            Invalidate("disconnected");return true;
        }
    }
    // Invoked on one armed deadline, not on a background polling loop.
    internal bool ExpireIfDue()
    {
        lock(gate){
            if(deadline is not { } until||clock.GetUtcNow()<until)return false;
            Invalidate("timeout");return true;
        }
    }
    internal bool Stop(OwnedSessionLease claimant)
    {
        lock(gate){
            if(!OwnsEvenDisconnected(claimant))return false;
            lease=default;offer=null;boundGeneration=0;outstanding=qualified=false;deadline=null;
            phase=OwnedSessionPhase.Idle;reason="idle";return true;
        }
    }
    bool Owns(OwnedSessionLease value)=>!disconnected&&OwnsEvenDisconnected(value);
    bool OwnsEvenDisconnected(OwnedSessionLease value)=>phase!=OwnedSessionPhase.Idle&&value.SessionId!=Guid.Empty&&value==lease;
    void Arm()=>deadline=clock.GetUtcNow()+timeout;
    void Invalidate(string why)
    {
        // Invalidate the lease itself after timeout/disconnect. The controller
        // must explicitly stop and create a new session, rather than accepting
        // stale callbacks from the previous process or device.
        outstanding=qualified=false;boundGeneration=0;deadline=null;offer=null;phase=OwnedSessionPhase.Suspended;reason=why;
        disconnected=true;
    }
    bool disconnected;
}