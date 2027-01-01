[CmdletBinding()]
param(
    [switch]$SkipCore,
    [switch]$SkipFlutter,
    [string]$CertPath,
    [string]$CertPassword,
    [string]$CertThumbprint,
    [string]$TimestampUrl = 'http://timestamp.digicert.com',
    [string]$DeployDirectory
)

$ErrorActionPreference = 'Stop'
$NeoRFRoot = Split-Path -Parent $PSScriptRoot

if ($CertPath -and $CertThumbprint) {
    throw 'CertPath 和 CertThumbprint 只能提供一个。'
}
$NeoRFSigningEnabled = [bool]($CertPath -or $CertThumbprint)
if ($CertPath) {
    $CertPath = (Resolve-Path -LiteralPath $CertPath).Path
}
if ($DeployDirectory) {
    $DeployDirectory = [System.IO.Path]::GetFullPath($DeployDirectory)
}

function Invoke-NeoRFExternal {
    param(
        [Parameter(Mandatory = $true)][string]$FilePath,
        [string[]]$Arguments = @(),
        [string]$WorkingDirectory
    )
    $previous = Get-Location
    if ($WorkingDirectory) {
        Set-Location -LiteralPath $WorkingDirectory
    }
    try {
        & $FilePath @Arguments
        if ($LASTEXITCODE -ne 0) {
            throw "$FilePath 执行失败，退出码 $LASTEXITCODE。"
        }
    } finally {
        Set-Location -LiteralPath $previous
    }
}

function Find-NeoRFVcRuntime {
    $candidates = @()
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (Test-Path -LiteralPath $vswhere) {
        $instances = & $vswhere -all -products * -property installationPath 2>$null
        foreach ($instance in $instances) {
            $redist = Join-Path $instance 'VC\Redist\MSVC'
            if (-not (Test-Path -LiteralPath $redist)) {
                continue
            }
            $candidates += Get-ChildItem -LiteralPath $redist -Recurse -Directory -Filter 'Microsoft.VC143.CRT' -ErrorAction SilentlyContinue |
                Where-Object { $_.FullName -match '\\x64\\Microsoft\.VC143\.CRT$' }
        }
    }
    foreach ($candidate in ($candidates | Sort-Object FullName -Descending)) {
        $directory = $candidate.FullName
        if ((Test-Path -LiteralPath (Join-Path $directory 'vcruntime140.dll')) -and
            (Test-Path -LiteralPath (Join-Path $directory 'vcruntime140_1.dll')) -and
            (Test-Path -LiteralPath (Join-Path $directory 'msvcp140.dll'))) {
            return $directory
        }
    }
    $system = Join-Path $env:SystemRoot 'System32'
    if ((Test-Path -LiteralPath (Join-Path $system 'vcruntime140.dll')) -and
        (Test-Path -LiteralPath (Join-Path $system 'vcruntime140_1.dll')) -and
        (Test-Path -LiteralPath (Join-Path $system 'msvcp140.dll'))) {
        return $system
    }
    throw '找不到 VC++ 运行库文件。'
}

function Find-NeoRFSignTool {
    $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    $found = Get-ChildItem -LiteralPath $kits -Recurse -Filter 'signtool.exe' -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -match '\\x64\\signtool\.exe$' } |
        Sort-Object FullName -Descending |
        Select-Object -First 1
    if ($null -eq $found) {
        throw '找不到 signtool.exe。'
    }
    return $found.FullName
}

if ($NeoRFSigningEnabled) {
    $script:NeoRFSignTool = Find-NeoRFSignTool
    if ($CertThumbprint) {
        $script:NeoRFSignMode = 'thumbprint'
    } else {
        $script:NeoRFSignMode = 'pfx'
    }
}

function Invoke-NeoRFSign {
    param([Parameter(Mandatory = $true)][string]$FilePath)
    if (-not $NeoRFSigningEnabled) {
        return
    }
    $arguments = @('sign', '/fd', 'SHA256')
    if ($script:NeoRFSignMode -eq 'thumbprint') {
        $arguments += @('/sha1', $CertThumbprint)
    } else {
        $arguments += @('/f', $CertPath)
        if ($CertPassword) {
            $arguments += @('/p', $CertPassword)
        }
    }
    $arguments += @('/tr', $TimestampUrl, '/td', 'SHA256', $FilePath)
    & $script:NeoRFSignTool @arguments
    if ($LASTEXITCODE -ne 0) {
        throw "签名失败：$FilePath"
    }
}

if (-not ('NeoRFArchiveTools' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;

public static class NeoRFArchiveTools
{
    private static readonly uint[] Table = BuildTable();

    [DllImport("cabinet.dll", SetLastError = true)]
    private static extern bool CreateCompressor(uint algorithm, IntPtr allocations, out IntPtr handle);

    [DllImport("cabinet.dll", SetLastError = true)]
    private static extern bool CloseCompressor(IntPtr handle);

    [DllImport("cabinet.dll", SetLastError = true, EntryPoint = "Compress")]
    private static extern bool NativeCompress(IntPtr handle, byte[] source, UIntPtr sourceSize, IntPtr destination, UIntPtr destinationSize, out UIntPtr result);

    private static uint[] BuildTable()
    {
        uint[] table = new uint[256];
        for (uint index = 0; index < 256; index++)
        {
            uint value = index;
            for (int bit = 0; bit < 8; bit++)
            {
                value = (value & 1) != 0 ? (value >> 1) ^ 0xEDB88320u : value >> 1;
            }
            table[index] = value;
        }
        return table;
    }

    public static uint Crc32(byte[] data)
    {
        uint crc = 0xFFFFFFFFu;
        for (int index = 0; index < data.Length; index++)
        {
            crc = (crc >> 8) ^ Table[(crc ^ data[index]) & 0xFF];
        }
        return crc ^ 0xFFFFFFFFu;
    }

    public static byte[] Compress(byte[] data)
    {
        if (data.Length == 0)
        {
            return new byte[0];
        }
        IntPtr compressor;
        if (!CreateCompressor(4u, IntPtr.Zero, out compressor))
        {
            throw new Win32Exception(Marshal.GetLastWin32Error());
        }
        try
        {
            UIntPtr required;
            NativeCompress(compressor, data, (UIntPtr)data.Length, IntPtr.Zero, UIntPtr.Zero, out required);
            int size = checked((int)required);
            if (size <= 0)
            {
                throw new Win32Exception(Marshal.GetLastWin32Error());
            }
            IntPtr buffer = Marshal.AllocHGlobal(size);
            try
            {
                UIntPtr written;
                if (!NativeCompress(compressor, data, (UIntPtr)data.Length, buffer, (UIntPtr)size, out written))
                {
                    throw new Win32Exception(Marshal.GetLastWin32Error());
                }
                byte[] output = new byte[checked((int)written)];
                Marshal.Copy(buffer, output, 0, output.Length);
                return output;
            }
            finally
            {
                Marshal.FreeHGlobal(buffer);
            }
        }
        finally
        {
            CloseCompressor(compressor);
        }
    }
}
'@
}

Write-Host '== 构建 NeoRF Core =='
if (-not $SkipCore) {
    $cargo = (Get-Command cargo -ErrorAction Stop).Source
    Invoke-NeoRFExternal -FilePath $cargo -Arguments @(
        'build', '--release', '--manifest-path', (Join-Path $NeoRFRoot 'core\Cargo.toml')
    )
}

Write-Host '== 构建 Flutter 应用 =='
if (-not $SkipFlutter) {
    $flutter = (Get-Command flutter -ErrorAction Stop).Source
    Invoke-NeoRFExternal -FilePath $flutter -Arguments @('build', 'windows', '--release') -WorkingDirectory (Join-Path $NeoRFRoot 'app')
}

$release = Join-Path $NeoRFRoot 'app\build\windows\x64\runner\Release'
if (-not (Test-Path -LiteralPath (Join-Path $release 'neorf_launcher.exe'))) {
    throw "找不到 Flutter 发布目录：$release"
}

Write-Host '== 整理单文件负载 =='
$packageDirectory = Join-Path $NeoRFRoot 'build\neorf-package'
$stage = Join-Path $packageDirectory 'payload'
if (Test-Path -LiteralPath $stage) {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
New-Item -ItemType Directory -Path $stage -Force | Out-Null
Copy-Item -Path (Join-Path $release '*') -Destination $stage -Recurse -Force

$stagedLauncher = Join-Path $stage 'neorf_launcher.exe'
$stagedExecutable = Join-Path $stage 'NeoRF.exe'
if (-not (Test-Path -LiteralPath $stagedLauncher)) {
    throw '发布目录缺少 neorf_launcher.exe。'
}
Move-Item -LiteralPath $stagedLauncher -Destination $stagedExecutable -Force

$vcRuntime = Find-NeoRFVcRuntime
foreach ($runtimeFile in @('vcruntime140.dll', 'vcruntime140_1.dll', 'msvcp140.dll')) {
    Copy-Item -LiteralPath (Join-Path $vcRuntime $runtimeFile) -Destination (Join-Path $stage $runtimeFile) -Force
}

$required = @(
    'NeoRF.exe',
    'flutter_windows.dll',
    'neorf_core.dll',
    'url_launcher_windows_plugin.dll',
    'dartjni.dll',
    'cnativeapi.dll',
    'vcruntime140.dll',
    'vcruntime140_1.dll',
    'msvcp140.dll',
    'data\app.so',
    'data\icudtl.dat',
    'data\flutter_assets\AssetManifest.bin'
)
foreach ($relative in $required) {
    if (-not (Test-Path -LiteralPath (Join-Path $stage $relative))) {
        throw "负载缺少必要文件：$relative"
    }
}

if ($NeoRFSigningEnabled) {
    Write-Host '== 签名内部二进制 =='
    Invoke-NeoRFSign -FilePath $stagedExecutable
    Invoke-NeoRFSign -FilePath (Join-Path $stage 'neorf_core.dll')
}

Write-Host '== 压缩内嵌负载 =='
$payloadPath = Join-Path $packageDirectory 'payload.bin'
$files = [System.IO.Directory]::GetFiles($stage, '*', [System.IO.SearchOption]::AllDirectories) | Sort-Object
$stream = [System.IO.File]::Create($payloadPath)
$writer = [System.IO.BinaryWriter]::new($stream)
try {
    $writer.Write([System.Text.Encoding]::ASCII.GetBytes('NRFPKG01'))
    $writer.Write([uint32]$files.Count)
    foreach ($file in $files) {
        $relative = [System.IO.Path]::GetRelativePath($stage, $file).Replace('\', '/')
        $pathBytes = [System.Text.Encoding]::UTF8.GetBytes($relative)
        $raw = [System.IO.File]::ReadAllBytes($file)
        $compressed = [NeoRFArchiveTools]::Compress($raw)
        $writer.Write([uint16]$pathBytes.Length)
        $writer.Write($pathBytes)
        $writer.Write([uint64]$raw.Length)
        $writer.Write([uint64]$compressed.Length)
        $writer.Write([uint32][NeoRFArchiveTools]::Crc32($raw))
        $writer.Write($compressed)
    }
} finally {
    $writer.Dispose()
    $stream.Dispose()
}

$bootstrapPayload = Join-Path $NeoRFRoot 'bootstrap\payload.bin'
Copy-Item -LiteralPath $payloadPath -Destination $bootstrapPayload -Force

Write-Host '== 构建引导程序 =='
$bootstrapBuild = Join-Path $NeoRFRoot 'build\bootstrap'
if (Test-Path -LiteralPath $bootstrapBuild) {
    Remove-Item -LiteralPath $bootstrapBuild -Recurse -Force
}
$cmake = (Get-Command cmake -ErrorAction Stop).Source
Invoke-NeoRFExternal -FilePath $cmake -Arguments @(
    '-S', (Join-Path $NeoRFRoot 'bootstrap'),
    '-B', $bootstrapBuild,
    '-G', 'Visual Studio 17 2022',
    '-A', 'x64'
)
Invoke-NeoRFExternal -FilePath $cmake -Arguments @(
    '--build', $bootstrapBuild, '--config', 'Release', '--parallel'
)

$builtExecutable = Join-Path $bootstrapBuild 'Release\NeoRF.exe'
if (-not (Test-Path -LiteralPath $builtExecutable)) {
    throw "找不到引导程序输出：$builtExecutable"
}

$dist = Join-Path $NeoRFRoot 'dist'
New-Item -ItemType Directory -Path $dist -Force | Out-Null
$finalExecutable = Join-Path $dist 'NeoRF.exe'
Copy-Item -LiteralPath $builtExecutable -Destination $finalExecutable -Force

if ($NeoRFSigningEnabled) {
    Write-Host '== 签名最终单文件 =='
    Invoke-NeoRFSign -FilePath $finalExecutable
}

if ($DeployDirectory) {
    New-Item -ItemType Directory -Path $DeployDirectory -Force | Out-Null
    Copy-Item -LiteralPath $finalExecutable -Destination (Join-Path $DeployDirectory 'NeoRF.exe') -Force
}

Remove-Item -LiteralPath $bootstrapPayload -Force -ErrorAction SilentlyContinue

$size = [math]::Round((Get-Item -LiteralPath $finalExecutable).Length / 1MB, 2)
$signature = Get-AuthenticodeSignature -LiteralPath $finalExecutable
Write-Host "输出：$finalExecutable（$size MB）"
Write-Host "签名状态：$($signature.Status)"
if ($DeployDirectory) {
    Write-Host "已同步：$DeployDirectory"
}
