param(
    [ValidateSet("test", "run", "release", "coverage")]
    [string]$Mode = "release",
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$ExtraArgs
)

$ErrorActionPreference = "Stop"

$sysroot = (rustc --print sysroot).Trim()
$llvmBin = "$sysroot\lib\rustlib\x86_64-pc-windows-gnu\bin"
$lld = "$llvmBin\rust-lld.exe"
$dlltool = "$env:TEMP\downish-llvm-dlltool.exe"

if (-not (Test-Path $dlltool)) {
    Copy-Item "$llvmBin\llvm-ar.exe" $dlltool -Force
}

$env:PATH = "$sysroot\bin;$llvmBin;$env:PATH"
$baseRustFlags = "-C linker=$lld -C linker-flavor=ld.lld -C dlltool=$dlltool"

switch ($Mode) {
    "test" {
        $env:RUSTFLAGS = $baseRustFlags
        cargo test --workspace @ExtraArgs
    }
    "run" {
        $env:RUSTFLAGS = $baseRustFlags
        cargo run -p downish-app -- @ExtraArgs
    }
    "release" {
        $env:RUSTFLAGS = $baseRustFlags
        cargo build --release -p downish-app @ExtraArgs
        & "$PSScriptRoot\embed-icon.ps1" -ExePath "target\release\downish.exe" -IcoPath "packages\downish-app\assets\downish.ico"
        $exe = Get-Item "target\release\downish.exe"
        Write-Host ("Built {0} ({1:N2} MB)" -f $exe.FullName, ($exe.Length / 1MB))
    }
    "coverage" {
        Remove-Item -Force -ErrorAction SilentlyContinue "downish-*.profraw", "downish.profdata"
        $env:LLVM_PROFILE_FILE = "downish-%p-%m.profraw"
        $env:RUSTFLAGS = "-C instrument-coverage $baseRustFlags"
        $json = cargo test -p downish-core --no-run --message-format=json | ConvertFrom-Json
        $bins = $json | Where-Object { $_.executable } | Select-Object -ExpandProperty executable -Unique
        cargo test -p downish-core
        $profraws = Get-ChildItem "downish-*.profraw" | Select-Object -ExpandProperty FullName
        & "$llvmBin\llvm-profdata.exe" merge -sparse @profraws -o "downish.profdata"
        $objArgs = @()
        foreach ($b in $bins) { $objArgs += @("--object", $b) }
        & "$llvmBin\llvm-cov.exe" report --use-color --instr-profile="downish.profdata" --ignore-filename-regex="\.cargo|rustc|tests\\" @objArgs
        Remove-Item -Force -ErrorAction SilentlyContinue "downish-*.profraw", "downish.profdata"
    }
}
