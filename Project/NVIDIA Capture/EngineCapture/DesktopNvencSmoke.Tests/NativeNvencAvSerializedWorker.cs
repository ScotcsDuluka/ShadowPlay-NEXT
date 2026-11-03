using System.Collections.Concurrent;
using DulukaEngine.Encoder;

/// <summary>
/// TEST-ONLY bounded multi-producer / single-native-writer queue.
/// Native MF SinkWriter/COM and one NativeNvencAvRecordingSession are created,
/// used, verified, and disposed on ONE dedicated thread. Separate video and
/// audio producers can submit concurrently, but MUST keep their individual
/// stream sequences monotonic. No real devices are opened.
/// </summary>
internal sealed class NativeNvencAvSerializedWorker : IDisposable
{
    private sealed record Command(
        Func<NativeNvencAvRecordingSession,string?> Execute,
        TaskCompletionSource<string?> Reply,bool Finish);
    private readonly BlockingCollection<Command> _queue;
    private readonly Thread _thread;
    private readonly TaskCompletionSource<bool> _ready=
        new(TaskCreationOptions.RunContinuationsAsynchronously);
    private readonly string _dir,_name;
    private readonly byte[] _headers;
    private Exception? _failure;
    private int _disposed,_completed;
    public string? LastVerifiedPath {get;private set;}
    public int MaxQueueLengthSeen {get;private set;}
    public NativeNvencAvSerializedWorker(string dir,string name,byte[] headers,
        int capacity=8)
    {
        if(capacity is < 2 or > 128)
            throw new ArgumentOutOfRangeException(nameof(capacity));
        _dir=dir;_name=name;_headers=headers.ToArray();
        _queue=new BlockingCollection<Command>(new ConcurrentQueue<Command>(),capacity);
        _thread=new Thread(WorkerMain){
            IsBackground=true,Name="Duluka TEST Native A/V MP4 SingleWriter"
        };
        _thread.Start();
        if(!_ready.Task.Wait(TimeSpan.FromSeconds(10)))
            throw new TimeoutException("native_single_writer_start_timeout");
        _ready.Task.GetAwaiter().GetResult();
    }
    private void WorkerMain()
    {
        try
        {
            using var native=new NativeNvencAvRecordingSession(_dir,_name,_headers);
            native.Start();
            _ready.TrySetResult(true);
            foreach(var item in _queue.GetConsumingEnumerable())
            {
                try
                {
                    string? result=item.Execute(native);
                    if(item.Finish)
                    {
                        LastVerifiedPath=result;
                        Interlocked.Exchange(ref _completed,1);
                    }
                    item.Reply.TrySetResult(result);
                    if(item.Finish){_queue.CompleteAdding();break;}
                }
                catch(Exception ex)
                {
                    _failure=ex;
                    item.Reply.TrySetException(ex);
                    _queue.CompleteAdding();
                    break;
                }
            }
        }
        catch(Exception ex){_failure=ex;_ready.TrySetException(ex);}
        finally
        {
            if(!_ready.Task.IsCompleted)
                _ready.TrySetException(new IOException("native_worker_exited_before_ready"));
            // Any unprocessed queued producer must observe the real failure,
            // not hang while waiting on a Reply after worker shutdown.
            while(_queue.TryTake(out var unhandled))
                unhandled.Reply.TrySetException(_failure ??
                    new OperationCanceledException("native_worker_terminated"));
        }
    }
    private Task<string?> Enqueue(Func<NativeNvencAvRecordingSession,string?> work,
        bool finish=false)
    {
        if(Volatile.Read(ref _disposed)!=0||
           Volatile.Read(ref _completed)!=0||_failure is not null||
           _queue.IsAddingCompleted)
            throw new InvalidOperationException("native_worker_terminal");
        var tcs=new TaskCompletionSource<string?>(
            TaskCreationOptions.RunContinuationsAsynchronously);
        try
        {
            if(!_queue.TryAdd(new Command(work,tcs,finish),2000))
                throw new TimeoutException("native_single_writer_bounded_backpressure");
        }
        catch(InvalidOperationException ex)
        {
            throw new InvalidOperationException("native_worker_queue_closed",ex);
        }
        int n=_queue.Count;
        if(n>MaxQueueLengthSeen)MaxQueueLengthSeen=n;
        return tcs.Task;
    }
    public Task QueueVideo(PacketMetadata meta,byte[] payload,
        long generation,long sequence,long rawQpc)
    {
        if(payload is null || payload.Length is < 6 or > 4_194_304)
            throw new ArgumentOutOfRangeException(nameof(payload));
        byte[] owned=payload.ToArray();
        return Enqueue(session=>{
            session.SubmitVideo(meta,owned,generation,sequence,rawQpc);
            return null;
        });
    }
    public Task QueuePcm(short[] pcm,int sequence,long position,long firstQpc100ns)
    {
        if(pcm is null || pcm.Length!=2048)
            throw new ArgumentOutOfRangeException(nameof(pcm));
        short[] owned=pcm.ToArray();
        return Enqueue(session=>{
            session.SubmitPcm(owned,sequence,position,firstQpc100ns);
            return null;
        });
    }
    public async Task<string> CompleteAndVerifyAsync(Action<bool,string> check)
    {
        string? file=await Enqueue(session=>session.FinishAndVerify(check),finish:true);
        if(file is null)throw new InvalidDataException("native_worker_verified_file_missing");
        return file;
    }
    public void Dispose()
    {
        if(Interlocked.Exchange(ref _disposed,1)!=0)return;
        if(!_queue.IsAddingCompleted)_queue.CompleteAdding();
        if(!_thread.Join(TimeSpan.FromSeconds(10)))
            throw new TimeoutException("native_single_writer_join_exceeded_10sec");
        _queue.Dispose();
    }
}
