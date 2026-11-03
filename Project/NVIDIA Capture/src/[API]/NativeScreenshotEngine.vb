Option Strict On
Option Explicit On
Option Infer On

Imports System
Imports System.Diagnostics
Imports System.IO
Imports System.Linq
Imports System.Threading
Imports DulukaEngine.Video
Imports Vortice.Direct3D
Imports Vortice.Direct3D11
Imports Vortice.DXGI
Imports SharpGen.Runtime
Imports ResultCode = Vortice.DXGI.ResultCode

' Native one-process screenshot engine: keeps a WARM D3D11 device + DXGI
' output between shots and takes the frame through IDXGIOutputDuplication
' directly — no per-shot process spawn for the GRAB itself; ffmpeg is
' spawned only to encode the PNG from the mapped BGRA rows.
'
' NO background ring: a continuously-acquired duplication burned GPU
' bandwidth while gaming (the game stuttered). The device stays warm; the
' duplication itself is created per shot (cheap) with the proven bounded
' retry for transient topology races.
'
' Desktop Duplication captures the FINAL display output, including
' exclusive-fullscreen games on Windows 10+ (the DWM-bypassing swapchain is
' still part of the duplicated output). Protected-content playback may
' return black frames — that is a content-protection limitation, not a
' capture failure.
'
' Thread-safety: every entry point SyncLocks; screenshots serialize.
' Invalidation: DeviceRemoved / AccessLost / resolution change drop the
' warm state entirely and the next shot rebuilds it.
Public NotInheritable Class NativeScreenshotEngine
    Private Sub New()
    End Sub

    Private Shared ReadOnly _sync As New Object()
    Private Shared _factory As IDXGIFactory1
    Private Shared _adapter As IDXGIAdapter1
    Private Shared _device As ID3D11Device
    Private Shared _context As ID3D11DeviceContext
    Private Shared _output As IDXGIOutput
    Private Shared _warmLuidLow As UInteger
    Private Shared _warmLuidHigh As Integer
    Private Shared _warmVendorId As UInteger
    Private Shared _warmDeviceId As UInteger
    Private Shared _warmOutputIndex As Integer = -1
    Private Shared _width As Integer
    Private Shared _height As Integer
    Private Shared _lastGrabStep As String = "none"

    Public Shared Sub PauseForRecording()
        ' No background ring: per-shot grabs need no coordination. Contract kept.
    End Sub

    Public Shared Sub ResumeAfterRecording()
        ' No background ring: nothing to re-arm. Contract kept.
    End Sub

    ' display/outputIndex/ffmpegPath mirror CaptureScreenshotEngine.TakeOne
    ' so the REST handler can try this engine first and fall back unchanged.
    Public Shared Function TakeInstant(display As CaptureDisplayCatalog.Display,
                                       ffmpegPath As String) As CaptureScreenshotEngine.Outcome
        Dim result As New CaptureScreenshotEngine.Outcome()
        If display Is Nothing Then
            result.ErrorCode = "capture_display_unavailable"
            Return result
        End If
        result.DisplayIndex = display.OutputIndex
        If display.Target Is Nothing OrElse Not display.Target.Adapter.HasLuid Then
            result.ErrorCode = "capture_display_identity_missing"
            Return result
        End If
        If String.IsNullOrWhiteSpace(ffmpegPath) OrElse Not IO.File.Exists(ffmpegPath) Then
            result.ErrorCode = "screenshot_ffmpeg_unavailable"
            Return result
        End If
        Dim dir = Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.MyPictures),
            "ShadowPlay NEXT", "Screenshots")
        SyncLock _sync
            Dim filename = "Screenshot_" & DateTime.Now.ToString("yyyy-MM-dd_HHmmss_fff") &
                "_" & Guid.NewGuid().ToString("N").Substring(0, 8) & ".png"
            Dim tempfile = Path.Combine(dir, "pending_" & filename)
            Directory.CreateDirectory(dir)
            ' Grab + encode in ONE pass: duplication → map → in-process GDI+
            ' PNG zero-copy over the mapped frame. No ffmpeg spawn for the
            ' screenshot itself.
            Try
                If Not GrabFrame(display, tempfile) Then
                    result.ErrorCode = "screenshot_native_grab_failed"
                    Return result
                End If
            Catch ex As Exception
                Dim hrText As String = ""
                If TypeOf ex Is SharpGenException Then hrText = ":0x" & Hex(DirectCast(ex, SharpGenException).ResultCode.Code)
                result.ErrorCode = "screenshot_native_" & ex.GetType().Name & ":" & _lastGrabStep & hrText
            End Try
            Try
                Dim bytes = IO.File.ReadAllBytes(tempfile)
                If Not CaptureScreenshotEngine.HasCompletePngSignature(bytes) Then
                    result.ErrorCode = "screenshot_png_signature_invalid"
                    Return result
                End If
                Dim destination = Path.Combine(dir, filename)
                IO.File.Move(tempfile, destination)
                result.Saved = True
                result.File = destination
            Catch ex As Exception
                result.ErrorCode = "screenshot_native_" & ex.GetType().Name
            End Try
            Return result
        End SyncLock
    End Function

    ' ─── warm device + duplication grab ───
    Private Shared Function GrabFrame(display As CaptureDisplayCatalog.Display,
                                      tempfile As String) As Boolean
        Dim target = display.Target
        If Not EnsureWarm(target, display.OutputIndex) Then
            Throw New InvalidOperationException("screenshot_warm_device_unavailable")
        End If
        Dim attempt As Integer = 0
        Do While attempt < 2
            attempt += 1
            Dim duplication As IDXGIOutputDuplication = Nothing
            Dim resource As IDXGIResource = Nothing
            Try
                Dim output1 As IDXGIOutput1 = Nothing
                Try
                    _lastGrabStep = "query_output1"
                    output1 = _output.QueryInterface(Of IDXGIOutput1)()
                    _lastGrabStep = "duplicate_output"
                    ' Transient E_INVALIDARG during desktop topology races — the
                    ' proven DdagrabBackend bounded retry: 3 × 250ms.
                    Dim dupLastEx As Exception = Nothing
                    For dupAttempt As Integer = 1 To 3
                        Try
                            duplication = output1.DuplicateOutput(_device)
                            dupLastEx = Nothing
                            Exit For
                        Catch dupEx As Exception
                            duplication = Nothing
                            dupLastEx = dupEx
                            If dupAttempt < 3 Then Threading.Thread.Sleep(250)
                        End Try
                    Next
                    If duplication Is Nothing Then
                        Throw If(dupLastEx, New InvalidOperationException("screenshot_duplicate_unavailable"))
                    End If
                Finally
                    output1?.Dispose()
                End Try

                _lastGrabStep = "acquire_frame"
                Dim info As OutduplFrameInfo = Nothing
                Dim hr As Result = duplication.AcquireNextFrame(1000, info, resource)
                If hr.Code = ResultCode.WaitTimeout.Code Then
                    ' Static desktop: one retry — the duplication delivers on
                    ' the next desktop update.
                    Continue Do
                End If
                hr.CheckError()

                Dim frameTexture As ID3D11Texture2D = resource.QueryInterface(Of ID3D11Texture2D)()
                Try
                    _lastGrabStep = "create_staging"
                    Dim readDesc As New Texture2DDescription() With {
                        .Width = CUInt(_width),
                        .Height = CUInt(_height),
                        .MipLevels = 1,
                        .ArraySize = 1,
                        .Format = Format.B8G8R8A8_UNorm,
                        .SampleDescription = New SampleDescription(1, 0),
                        .Usage = ResourceUsage.Staging,
                        .CPUAccessFlags = CpuAccessFlags.Read,
                        .MiscFlags = ResourceOptionFlags.None
                    }
                    _lastGrabStep = "create_staging_ok"
                    Dim staging As ID3D11Texture2D = _device.CreateTexture2D(readDesc)
                    Try
                        _lastGrabStep = "copy_frame"
                        _context.CopyResource(staging, frameTexture)
                        _lastGrabStep = "map_staging"
                        Dim map As MappedSubresource = Nothing
                        _context.Map(staging, 0UI, MapMode.Read, Vortice.Direct3D11.MapFlags.None, map)
                        Try
                            If map.DataPointer = IntPtr.Zero Then
                                Throw New InvalidOperationException("screenshot_map_null")
                            End If
                            ' Zero-copy GDI+ PNG encode over the mapped frame:
                            ' the Bitmap wraps the staging rows directly (the
                            ' row stride is passed explicitly, so D3D padding
                            ' is handled by the Bitmap itself).
                            _lastGrabStep = "png_encode"
                            Dim stride As Integer = CInt(map.RowPitch)
                            Using bmp As New System.Drawing.Bitmap(
                                    _width, _height, stride,
                                    System.Drawing.Imaging.PixelFormat.Format32bppArgb,
                                    map.DataPointer)
                                bmp.Save(tempfile, System.Drawing.Imaging.ImageFormat.Png)
                            End Using
                        Finally
                            _context.Unmap(staging, 0UI)
                        End Try
                    Finally
                        staging.Dispose()
                    End Try
                Finally
                    frameTexture.Dispose()
                End Try
                Return True
            Catch ex As SharpGenException When ex.ResultCode.Code = ResultCode.DeviceRemoved.Code OrElse
                                                   ex.ResultCode.Code = ResultCode.AccessLost.Code
                ' Driver reset / duplication invalidated: drop the whole warm
                ' state and rebuild once — same recovery model as the
                ' recording backend (ADR §D).
                DropWarm()
                If attempt >= 2 Then
                    Dim hrText As String = ":0x" & Hex(ex.ResultCode.Code)
                    Throw New InvalidOperationException("screenshot_grab_failed" & hrText, ex)
                End If
                If Not EnsureWarm(target, display.OutputIndex) Then
                    Throw New InvalidOperationException("screenshot_warm_device_unavailable")
                End If
            End Try
        Loop
        Throw New InvalidOperationException("screenshot_grab_exhausted")
    End Function

    ' ─── warm device lifecycle ───
    Private Shared Function EnsureWarm(target As CaptureTarget, outputIndex As Integer) As Boolean
        If _device IsNot Nothing AndAlso _output IsNot Nothing AndAlso
           _warmLuidLow = target.Adapter.Low AndAlso _warmLuidHigh = target.Adapter.High AndAlso
           _warmVendorId = target.Adapter.VendorId AndAlso _warmDeviceId = target.Adapter.DeviceId AndAlso
           _warmOutputIndex = outputIndex Then
            Return True
        End If
        DropWarm()

        _factory = DXGI.CreateDXGIFactory1(Of IDXGIFactory1)()
        Dim adapterIdx As Integer = 0
        Dim found As IDXGIAdapter1 = Nothing
        Dim candidate As IDXGIAdapter1 = Nothing
        Do While _factory.EnumAdapters1(CUInt(adapterIdx), candidate).Success
            Dim desc As AdapterDescription1 = candidate.Description1
            If desc.Luid.LowPart = target.Adapter.Low AndAlso desc.Luid.HighPart = target.Adapter.High AndAlso
                desc.VendorId = target.Adapter.VendorId AndAlso desc.DeviceId = target.Adapter.DeviceId Then
                found = candidate
                Exit Do
            End If
            candidate.Dispose()
            adapterIdx += 1
        Loop
        If found Is Nothing Then Return False
        _adapter = found

        Dim levels As FeatureLevel() = {FeatureLevel.Level_11_1, FeatureLevel.Level_11_0}
        D3D11.D3D11CreateDevice(_adapter, DriverType.Unknown,
            DeviceCreationFlags.BgraSupport Or DeviceCreationFlags.VideoSupport,
            levels, _device, _context).CheckError()

        Using dxgiDevice = _device.QueryInterface(Of IDXGIDevice)()
            Using parent = dxgiDevice.GetParent(Of IDXGIAdapter)()
                Dim actual = parent.Description
                If actual.Luid.LowPart <> target.Adapter.Low OrElse actual.Luid.HighPart <> target.Adapter.High Then
                    Throw New InvalidOperationException("screenshot_device_adapter_mismatch")
                End If
            End Using
        End Using

        Dim multithread As ID3D11Multithread = _context.QueryInterface(Of ID3D11Multithread)()
        multithread.SetMultithreadProtected(True)
        multithread.Dispose()

        ' Output selection — the DdagrabBackend lesson: blindly taking output
        ' #N can select a DETACHED entry (virtual/disabled output on
        ' multi-adapter rigs) and DuplicateOutput then fails E_INVALIDARG
        ' (0x80070057). Prefer the requested index ONLY when attached;
        ' otherwise fall back to the first attached output on this adapter.
        Dim output As IDXGIOutput = Nothing
        Dim scanIdx As Integer = 0
        Dim firstAttached As IDXGIOutput = Nothing
        Do While _adapter.EnumOutputs(CUInt(scanIdx), output).Success
            Dim attached As Boolean = output.Description.AttachedToDesktop
            If attached Then
                If firstAttached Is Nothing Then firstAttached = output
                If scanIdx = outputIndex Then Exit Do
            End If
            If output IsNot Nothing AndAlso output IsNot firstAttached Then
                output.Dispose()
                output = Nothing
            End If
            scanIdx += 1
        Loop
        If output Is Nothing AndAlso firstAttached IsNot Nothing Then
            output = firstAttached
        End If
        If output Is Nothing Then Throw New InvalidOperationException("screenshot_output_disconnected")
        _output = output

        Dim outDesc As OutputDescription = _output.Description
        _width = outDesc.DesktopCoordinates.Right - outDesc.DesktopCoordinates.Left
        _height = outDesc.DesktopCoordinates.Bottom - outDesc.DesktopCoordinates.Top
        If _width <= 0 OrElse _height <= 0 Then Throw New InvalidOperationException("screenshot_output_geometry_invalid")
        _warmLuidLow = target.Adapter.Low
        _warmLuidHigh = target.Adapter.High
        _warmVendorId = target.Adapter.VendorId
        _warmDeviceId = target.Adapter.DeviceId
        _warmOutputIndex = outputIndex
        Return True
    End Function

    Private Shared Sub DropWarm()
        _output?.Dispose() : _output = Nothing
        _context?.Dispose() : _context = Nothing
        _device?.Dispose() : _device = Nothing
        _adapter?.Dispose() : _adapter = Nothing
        _factory?.Dispose() : _factory = Nothing
        _warmLuidLow = 0UI : _warmLuidHigh = 0
        _warmVendorId = 0UI : _warmDeviceId = 0UI
        _warmOutputIndex = -1
        _width = 0 : _height = 0
    End Sub
End Class
