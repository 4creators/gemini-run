$pipeName = "condriver-telemetry-test"
$pipePath = "\\.\pipe\$pipeName"

# Create named pipe server in background
$runspace = [runspacefactory]::CreateRunspace()
$runspace.Open()
$pipeline = $runspace.CreatePipeline()
$pipeline.Commands.AddScript({
    try {
        $pipe = New-Object System.IO.Pipes.NamedPipeServerStream("condriver-telemetry-test", 'In', 1, 'Byte')
        $pipe.WaitForConnection()
        $reader = New-Object System.IO.StreamReader($pipe)
        $outPath = ".\artifacts\Debug\x64\pipe_output.log"
        while ($pipe.IsConnected) {
            $line = $reader.ReadLine()
            if ($null -ne $line) {
                Add-Content -Path $outPath -Value "PIPE RECEIVED: $line"
            } else {
                Start-Sleep -Milliseconds 10
            }
        }
        $reader.Dispose()
        $pipe.Dispose()
    } catch {
        Add-Content -Path ".\artifacts\Debug\x64\pipe_output.log" -Value "PIPE ERROR: $_"
    }
})
$pipeline.InvokeAsync() | Out-Null

Start-Sleep -Seconds 1

& ".\artifacts\Debug\x64\OpenConsole.exe" --headless --driver-pipe $pipePath -- "cmd.exe" /c "echo Line 1 && echo Line 2 && echo Line 3 && ping 127.0.0.1 -n 2 > nul"

Start-Sleep -Seconds 1
$pipeline.Stop() | Out-Null
$runspace.Dispose()