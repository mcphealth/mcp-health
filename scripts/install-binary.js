const https    = require('https');
const fs       = require('fs');
const path     = require('path');
const os       = require('os');

const VERSION  = require('../package.json').version;
const REPO     = 'mcphealth/mcp-vulnerability-health-scanner';
const BIN_DIR  = path.join(__dirname, '..', 'bin');

function getBinaryName() {
  const platform = os.platform();
  const arch     = os.arch();

  const map = {
    'darwin-x64':   'mcp-health-macos-x64',
    'darwin-arm64': 'mcp-health-macos-arm64',
    'linux-x64':    'mcp-health-linux-x64',
    'linux-arm64':  'mcp-health-linux-arm64',
    'win32-x64':    'mcp-health-windows-x64.exe',
  };

  const key = `${platform}-${arch}`;
  if (!map[key]) {
    console.error(`Unsupported platform: ${key}`);
    process.exit(1);
  }
  return map[key];
}

function download(url, dest) {
  return new Promise((resolve, reject) => {
    const file = fs.createWriteStream(dest);
    https.get(url, (res) => {
      if (res.statusCode === 302 || res.statusCode === 301) {
        file.close();
        fs.unlinkSync(dest);
        return download(res.headers.location, dest)
          .then(resolve).catch(reject);
      }
      if (res.statusCode !== 200) {
        reject(new Error(`HTTP ${res.statusCode}`));
        return;
      }
      res.pipe(file);
      file.on('finish', () => { file.close(); resolve(); });
    }).on('error', reject);
  });
}

async function main() {
  const binaryName = getBinaryName();
  const url = `https://github.com/${REPO}/releases/download/v${VERSION}/${binaryName}`;
  const localName  = os.platform() === 'win32' ? 'mcp-health.exe' : 'mcp-health-bin';
  const destPath   = path.join(BIN_DIR, localName);

  fs.mkdirSync(BIN_DIR, { recursive: true });

  console.log(`  Downloading mcp-health ${VERSION} for ${os.platform()}-${os.arch()}...`);

  try {
    await download(url, destPath);
    if (os.platform() !== 'win32') {
      fs.chmodSync(destPath, 0o755);
    }
    console.log('  ✓ mcp-health installed successfully');
  } catch (err) {
    console.error(`  ✗ Download failed: ${err.message}`);
    console.error(`  Manual install: https://github.com/${REPO}/releases`);
    process.exit(1);
  }
}

main();
