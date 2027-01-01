# Build a local receiver for one or more bound TRAE CN Auto tasks in one
# project. The VSIX contains private path and session data. Keep it outside
# the checkout and never publish it.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Workspace,
    [Parameter(Mandatory)][string[]]$SessionId,
    [Parameter(Mandatory)][string]$Destination,
    [switch]$AllowStart
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'The receiver currently supports Windows only.' }
$root = (Get-Item -LiteralPath (Join-Path $PSScriptRoot '..\..')).FullName
$source = Join-Path $PSScriptRoot '..\crates\agents\src\trae\observer.cjs'
$project = Get-Item -LiteralPath $Workspace
if (!$project.PSIsContainer -or $project.FullName -notmatch '^[a-zA-Z]:\\' -or
    $SessionId.Count -lt 1) { throw 'Expected one local project and its TRAE CN session ids.' }
foreach ($id in $SessionId) {
    if ($id -cnotmatch '\Atrae-cn:[a-zA-Z0-9_-]{1,116}\z') {
        throw 'Every SessionId must be trae-cn:<native id>.'
    }
}
$SessionId = @($SessionId | Select-Object -Unique)
if (![IO.Path]::IsPathRooted($Destination)) { throw 'Use an absolute output path.' }
$path = [IO.Path]::GetFullPath($Destination)
if ([IO.Path]::GetExtension($path) -ne '.vsix' -or
    $path.StartsWith($root + '\',[StringComparison]::OrdinalIgnoreCase)) {
    throw 'Choose a .vsix file outside the source checkout.'
}
$name = 'agent-hud-trae-mailbox'
$version = '0.5.2'
$label = 'Agent HUD local TRAE receiver'
$manifest = [ordered]@{
    name=$name
    publisher='local-hud'
    displayName=$label
    description=if ($AllowStart) { 'Wake bound Auto sessions and explicitly create a new task in the TRAE CN IDE window.' } else { 'Wake bound Auto sessions in the TRAE CN IDE window.' }
    version=$version
    engines=@{vscode='^1.85.0'}
    extensionKind=@('ui')
    activationEvents=@('onStartupFinished')
    capabilities=@{untrustedWorkspaces=@{supported=$false}}
    main='./extension.js'
}
$files = [ordered]@{
    'extension/package.json' = ($manifest | ConvertTo-Json -Depth 5)
    'extension/extension.js' = [IO.File]::ReadAllText($source)
    'extension/binding.json' = (@{workspace=$project.FullName;sessionId=$SessionId[0];sessions=$SessionId;allowStart=[bool]$AllowStart} | ConvertTo-Json -Compress)
    '[Content_Types].xml' = @'
<?xml version="1.0" encoding="utf-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="json" ContentType="application/json"/>
  <Default Extension="js" ContentType="application/javascript"/>
  <Default Extension="vsixmanifest" ContentType="text/xml"/>
</Types>
'@
    'extension.vsixmanifest' = @"
<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011">
  <Metadata>
    <Identity Language="en-US" Id="$name" Version="$version" Publisher="local-hud"/>
    <DisplayName>$label</DisplayName>
    <Description>Local session receiver for the TRAE CN IDE window</Description>
    <Categories>Other</Categories>
    <Properties>
      <Property Id="Microsoft.VisualStudio.Code.Engine" Value="^1.85.0"/>
      <Property Id="Microsoft.VisualStudio.Code.ExtensionKind" Value="ui"/>
      <Property Id="Microsoft.VisualStudio.Code.ExecutesCode" Value="true"/>
    </Properties>
  </Metadata>
  <Installation><InstallationTarget Id="Microsoft.VisualStudio.Code"/></Installation>
  <Dependencies/>
  <Assets><Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true"/></Assets>
</PackageManifest>
"@
}
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [IO.Compression.ZipFile]::Open($path,[IO.Compression.ZipArchiveMode]::Create)
try {
    foreach ($part in $files.GetEnumerator()) {
        $entry = $zip.CreateEntry($part.Key)
        $writer = [IO.StreamWriter]::new($entry.Open(),[Text.UTF8Encoding]::new($false))
        try { $writer.Write($part.Value) } finally { $writer.Dispose() }
    }
} finally { $zip.Dispose() }
Get-Item -LiteralPath $path | Select-Object Name, Length
