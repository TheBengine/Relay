"""Regress Windows PowerShell hosting with a Rust-canonicalized local path."""
from __future__ import annotations

import json
from pathlib import Path
import subprocess
import tempfile


def main():
    project = Path(__file__).resolve().parents[1]
    shell = Path(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe")
    helper = str(project / "scripts" / "hosting-paths.ps1").replace("'", "''")
    code = r"""
. '__HELPER__'
$normal='C:\Relay test\profile\server-data'
$verbatim='\\?\'+$normal
foreach($inputPath in @($normal,$verbatim)){
    $resolved=Resolve-RelayDataDirectory -DataDirectory $inputPath
    if($resolved -cne $normal){throw 'Explicit data folder changed'}
    if((Join-Path $resolved 'managed-instance.json') -cne ($normal+'\managed-instance.json')){
        throw 'Windows PowerShell cannot combine the resolved path'
    }
}
$env:RELAY_SERVER_DATA_DIR=$verbatim
if((Resolve-RelayDataDirectory) -cne $normal){throw 'Environment data folder changed'}
if((Resolve-RelayDataDirectory -DataDirectory 'C:\Explicit choice') -cne 'C:\Explicit choice'){
    throw 'Explicit folder must take precedence'
}
# A server that is closing deletes its files while the next start looks at them.
$folder='__FOLDER__'
$passing=Join-Path $folder 'server-runtime.json'
Set-Content -LiteralPath $passing -Value '{}'
$item=Get-Item -LiteralPath $passing -Force
Remove-Item -LiteralPath $passing
if(Test-RelayRedirect $item){throw 'A file that was just deleted is taken for a redirect'}
$real=New-Item -ItemType Directory -Path (Join-Path $folder 'real')
$link=New-Item -ItemType Junction -Path (Join-Path $folder 'link') -Value $real.FullName
if(Test-RelayRedirect $real){throw 'An ordinary folder is taken for a redirect'}
if(-not(Test-RelayRedirect (Get-Item -LiteralPath $link.FullName -Force))){throw 'A junction is not refused'}
[IO.Directory]::Delete($link.FullName)
'Local canonical paths and precedence passed'
""".replace("__HELPER__", helper)
    with tempfile.TemporaryDirectory() as folder:
        code = code.replace("__FOLDER__", folder.replace("'", "''"))
        result = subprocess.run(
            [str(shell), "-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", code],
            capture_output=True, text=True, timeout=20,
        )
    if result.returncode:
        raise AssertionError(result.stdout + result.stderr)
    print(json.dumps({"windows_powershell_canonical_path": True, "argument_precedence": True, "deleted_file_is_no_redirect": True}))


if __name__ == "__main__":
    main()
