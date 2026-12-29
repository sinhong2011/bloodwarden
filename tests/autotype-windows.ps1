#requires -Version 7
# Run after tests/build-autotype.ps1. The user controls all focus and input.
param([string]$Bin="$PSScriptRoot/../target/release")
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Windows.Forms
$exe=Get-Item "$Bin/autotype-fixture.exe"
$root=New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ("Bloodwarden-UI-"+[guid]::NewGuid()))
$form=[Windows.Forms.Form]::new()
$form.Text='Example | Bloodwarden Auto-Type Test'
$form.TopMost=$true
$form.add_Activated({$form.TopMost=$false})
$form.StartPosition='CenterScreen'
$form.ClientSize=[Drawing.Size]::new(500,190)
$form.Font=[Drawing.Font]::new('Microsoft JhengHei UI',11)
$title=[Windows.Forms.Label]::new()
$title.SetBounds(16,14,470,26)
$title.Text='點選第一欄，按 Ctrl+Alt+Shift+F，選 Example 後按 Enter'
$user=[Windows.Forms.TextBox]::new()
$user.SetBounds(16,50,465,30)
$secret=[Windows.Forms.TextBox]::new()
$secret.SetBounds(16,92,465,30)
$secret.UseSystemPasswordChar=$true
$status=[Windows.Forms.Label]::new()
$status.SetBounds(16,140,470,36)
$status.Text='只用測試帳號，不需輸入任何密碼。關閉此視窗即結束。'
$form.Controls.AddRange(@($title,$user,$secret,$status))
$secret.add_TextChanged({
    if($user.Text -ceq 'Example@example.org' -and $secret.Text -ceq 'fixture-測試😀'){
        $status.Text='驗證成功，帳號和密碼都已填入。可關閉此測試視窗。'
        $status.ForeColor=[Drawing.Color]::DarkGreen
        Write-Host 'PASS username and masked Unicode password'
    }
})
$timer=[Windows.Forms.Timer]::new()
$timer.Interval=300000
$timer.add_Tick({$form.Close()})
try {
    $process=Start-Process -FilePath $exe.FullName -WindowStyle Hidden -PassThru -Environment @{BLOODWARDEN_AUTOTYPE_FIXTURE=$root.FullName}
    $timer.Start()
    $form.Show()
    if(!$form.Visible){$form.Hide();$form.Show()}
    $form.add_FormClosed({[Windows.Forms.Application]::ExitThread()})
    [Windows.Forms.Application]::Run()
} finally {
    $timer.Dispose()
    $form.Dispose()
    if($process -and !$process.HasExited -and $process.Path -eq $exe.FullName){$process.Kill();$process.WaitForExit()}
    $db=Join-Path $root.FullName 'AutoType.kdbx'
    if(Test-Path -LiteralPath $db){Remove-Item -LiteralPath $db}
    [IO.Directory]::Delete($root.FullName)
}
