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
$dlltool = "$env:TEMP\wizzymark-llvm-dlltool.exe"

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
        cargo run -p wizzymark-app -- @ExtraArgs
    }
    "release" {
        $env:RUSTFLAGS = $baseRustFlags
        cargo build --release -p wizzymark-app @ExtraArgs
        $exe = Get-Item "target\release\wizzymark.exe"
        Write-Host ("Built {0} ({1:N2} MB)" -f $exe.FullName, ($exe.Length / 1MB))
    }
    "coverage" {
        Remove-Item -Force -ErrorAction SilentlyContinue "wizzymark-*.profraw", "wizzymark.profdata"
        $env:LLVM_PROFILE_FILE = "wizzymark-%p-%m.profraw"
        $env:RUSTFLAGS = "-C instrument-coverage $baseRustFlags"
        $json = cargo test -p wizzymark-core --no-run --message-format=json | ConvertFrom-Json
        $bins = $json | Where-Object { $_.executable } | Select-Object -ExpandProperty executable -Unique
        cargo test -p wizzymark-core
        $profraws = Get-ChildItem "wizzymark-*.profraw" | Select-Object -ExpandProperty FullName
        & "$llvmBin\llvm-profdata.exe" merge -sparse @profraws -o "wizzymark.profdata"
        $objArgs = @()
        foreach ($b in $bins) { $objArgs += @("--object", $b) }
        & "$llvmBin\llvm-cov.exe" report --use-color --instr-profile="wizzymark.profdata" --ignore-filename-regex="\.cargo|rustc|tests\\" @objArgs
        Remove-Item -Force -ErrorAction SilentlyContinue "wizzymark-*.profraw", "wizzymark.profdata"
    }
}
