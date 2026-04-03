const aboutButton = document.getElementById('about-btn');
const aboutCloseButton = document.getElementById('about-close');
const aboutDialog = document.getElementById('about-dialog');
const aboutGenerated = document.getElementById('about-generated');
const aboutVersions = document.getElementById('about-versions');
const aboutChecks = document.getElementById('about-checks');
const aboutFiles = document.getElementById('about-files');
const bundleMeta = document.getElementById('bundle-meta');
const bundleName = document.getElementById('bundle-name');
const canvas = document.getElementById('render-canvas');
const errorBox = document.getElementById('error-box');
const errorDismiss = document.getElementById('error-dismiss');
const errorText = document.getElementById('error-text');
const freshnessMeta = document.getElementById('freshness-meta');
const freshnessName = document.getElementById('freshness-name');
const noWebgpu = document.getElementById('no-webgpu');
const rebuildButton = document.getElementById('rebuild-btn');
const reloadButton = document.getElementById('reload-btn');
const runtimeMeta = document.getElementById('runtime-meta');
const runtimeName = document.getElementById('runtime-name');
const sidecarState = document.getElementById('sidecar-state');
const slideFps = document.getElementById('slide-fps');
const slideName = document.getElementById('slide-name');
const slideSource = document.getElementById('slide-source');
const statusBar = document.getElementById('status-bar');
const statusSpinner = document.getElementById('status-spinner');
const statusText = document.getElementById('status-text');

const BUNDLE_URL = '/bundle/air_quality.vzglyd';
const ABOUT_URL = '/api/about';
const REBUILD_URL = '/api/rebuild';

let hostFactory = null;
let webHost = null;
let rafId = 0;
let runtimeStarted = false;

function setStatus(message, spinning = false) {
  statusBar.hidden = false;
  statusText.textContent = message;
  statusSpinner.hidden = !spinning;
}

function clearStatus() {
  statusBar.hidden = true;
  statusText.textContent = '';
  statusSpinner.hidden = true;
}

function showError(message) {
  errorBox.hidden = false;
  errorText.textContent = message;
  console.error('[air-quality-preview]', message);
}

function hideError() {
  errorBox.hidden = true;
  errorText.textContent = '';
}

function shortHash(value) {
  if (!value) return 'missing';
  return `${value.slice(0, 12)}…`;
}

function formatBytes(bytes) {
  if (bytes == null) return 'missing';
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function setBusy(busy) {
  rebuildButton.disabled = busy;
  reloadButton.disabled = busy;
  aboutButton.disabled = busy;
}

function renderVersions(versions) {
  aboutVersions.replaceChildren();
  for (const entry of versions) {
    const card = document.createElement('article');
    card.className = 'version-card';

    const label = document.createElement('span');
    label.className = 'card-label';
    label.textContent = entry.label;

    const value = document.createElement('strong');
    value.textContent = entry.value;

    card.append(label, value);
    aboutVersions.append(card);
  }
}

function renderChecks(checks) {
  aboutChecks.replaceChildren();
  for (const check of checks) {
    const card = document.createElement('article');
    card.className = 'check-card';
    if (check.stale) card.classList.add('is-stale');

    const header = document.createElement('div');
    header.className = 'check-head';

    const title = document.createElement('strong');
    title.textContent = check.label;

    const badge = document.createElement('span');
    badge.className = `status-pill ${check.stale ? 'is-stale' : 'is-fresh'}`;
    badge.textContent = check.stale ? 'Stale' : 'Fresh';

    header.append(title, badge);

    const hint = document.createElement('p');
    hint.className = 'hint';
    hint.textContent = `Tracks ${check.dependency_hint}`;

    const summary = document.createElement('p');
    summary.className = 'summary-copy';
    summary.textContent = check.summary;

    card.append(header, hint, summary);

    if (check.newest_dependency) {
      const dep = document.createElement('p');
      dep.className = 'meta-line';
      dep.textContent = `Newest dependency: ${check.newest_dependency.path} · ${check.newest_dependency.modified_utc ?? 'unknown'}`;
      card.append(dep);
    }

    const outputList = document.createElement('div');
    outputList.className = 'output-list';
    for (const output of check.outputs) {
      const item = document.createElement('div');
      item.className = 'output-item';

      const heading = document.createElement('div');
      heading.className = 'output-heading';
      heading.textContent = output.path;

      const meta = document.createElement('div');
      meta.className = 'output-meta';
      meta.textContent = `${formatBytes(output.size_bytes)} · ${output.modified_utc ?? 'unknown'} · ${shortHash(output.sha256)}`;

      item.append(heading, meta);
      outputList.append(item);
    }

    card.append(outputList);
    aboutChecks.append(card);
  }
}

function renderTrackedFiles(files) {
  aboutFiles.replaceChildren();
  for (const file of files) {
    const row = document.createElement('article');
    row.className = 'file-row';

    const label = document.createElement('strong');
    label.textContent = file.label;

    const path = document.createElement('code');
    path.textContent = file.path;

    const meta = document.createElement('span');
    meta.className = 'file-meta';
    meta.textContent = `${formatBytes(file.size_bytes)} · ${file.modified_utc ?? 'unknown'} · ${shortHash(file.sha256)}`;

    row.append(label, path, meta);
    aboutFiles.append(row);
  }
}

function updateSummary(about) {
  const staleChecks = about.checks.filter((check) => check.stale);
  freshnessName.textContent = staleChecks.length === 0 ? 'Everything fresh' : `${staleChecks.length} stale checks`;
  freshnessMeta.textContent = staleChecks.length === 0
    ? `Last inspected ${about.generated_at_utc}`
    : staleChecks.map((check) => check.label).join(' · ');

  bundleName.textContent = about.server.bundle_url.split('/').pop() ?? 'air_quality.vzglyd';
  const bundleCheck = about.checks.find((check) => check.label === 'Bundle Archive');
  const bundleOutput = bundleCheck?.outputs?.[0];
  bundleMeta.textContent = bundleOutput
    ? `${formatBytes(bundleOutput.size_bytes)} · ${bundleOutput.modified_utc ?? 'unknown'}`
    : 'Bundle metadata unavailable';

  runtimeName.textContent = `${about.versions.find((entry) => entry.label === 'Web runtime crate')?.value ?? 'unknown'} runtime`;
  runtimeMeta.textContent = `${about.server.preview_url} · started ${about.server.started_at_utc}`;
}

async function fetchAbout() {
  const response = await fetch(`${ABOUT_URL}?ts=${Date.now()}`, { cache: 'no-store' });
  if (!response.ok) {
    throw new Error(await response.text() || `About request failed with ${response.status}`);
  }
  return response.json();
}

async function ensureRuntime() {
  if (runtimeStarted) return;
  if (!navigator.gpu) {
    noWebgpu.hidden = false;
    throw new Error('WebGPU is not available in this browser');
  }

  setStatus('Loading browser runtime…', true);
  const module = await import('/vendor/web-preview/pkg/vzglyd_web.js');
  await module.default();
  hostFactory = module.WebHost;
  runtimeStarted = true;
  clearStatus();
}

function destroyHost() {
  if (rafId) {
    cancelAnimationFrame(rafId);
    rafId = 0;
  }
  if (webHost) {
    webHost.teardown();
    webHost = null;
  }
}

function startLoop() {
  const frame = (timestamp) => {
    if (!webHost) return;
    try {
      webHost.frame(timestamp);
      const stats = webHost.stats() || {};
      slideFps.textContent = `${Math.round(stats.fps ?? 0)} fps`;
      sidecarState.textContent = stats.sidecarActive ? 'Sidecar active' : 'Sidecar idle';
      rafId = requestAnimationFrame(frame);
    } catch (error) {
      showError(`Render loop failed: ${error.message}`);
    }
  };

  rafId = requestAnimationFrame(frame);
}

async function loadBundle() {
  await ensureRuntime();
  destroyHost();

  hideError();
  setStatus('Loading local bundle…', true);

  const response = await fetch(`${BUNDLE_URL}?ts=${Date.now()}`, { cache: 'no-store' });
  if (!response.ok) {
    throw new Error(await response.text() || `Bundle request failed with ${response.status}`);
  }

  const bytes = new Uint8Array(await response.arrayBuffer());
  webHost = new hostFactory(canvas, {
    networkPolicy: 'any_https',
  });

  await webHost.loadBundle(bytes, { logLoadSummary: true });
  const stats = webHost.stats() || {};
  slideName.textContent = stats.slideName || stats.manifestName || 'Air Quality';
  slideSource.textContent = BUNDLE_URL;
  slideFps.textContent = `${Math.round(stats.fps ?? 0)} fps`;
  sidecarState.textContent = stats.sidecarActive ? 'Sidecar active' : 'Sidecar idle';

  startLoop();
  clearStatus();
}

async function refreshAbout() {
  const about = await fetchAbout();
  aboutGenerated.textContent = `Metadata generated ${about.generated_at_utc}`;
  renderVersions(about.versions);
  renderChecks(about.checks);
  renderTrackedFiles(about.tracked_files);
  updateSummary(about);
  return about;
}

async function rebuildEverything() {
  setBusy(true);
  hideError();
  setStatus('Rebuilding slide, sidecar, bundle, and browser runtime…', true);
  const response = await fetch(REBUILD_URL, {
    method: 'POST',
    cache: 'no-store',
  });
  if (!response.ok) {
    throw new Error(await response.text() || `Rebuild failed with ${response.status}`);
  }
  const about = await response.json();
  aboutGenerated.textContent = `Metadata generated ${about.generated_at_utc}`;
  renderVersions(about.versions);
  renderChecks(about.checks);
  renderTrackedFiles(about.tracked_files);
  updateSummary(about);
  await loadBundle();
  clearStatus();
  setBusy(false);
}

aboutButton.addEventListener('click', async () => {
  try {
    setStatus('Refreshing about metadata…', true);
    await refreshAbout();
    clearStatus();
    aboutDialog.showModal();
  } catch (error) {
    showError(`Failed to load about metadata: ${error.message}`);
  }
});

aboutCloseButton.addEventListener('click', () => {
  aboutDialog.close();
});

rebuildButton.addEventListener('click', async () => {
  try {
    await rebuildEverything();
  } catch (error) {
    showError(`Rebuild failed: ${error.message}`);
    clearStatus();
    setBusy(false);
  }
});

reloadButton.addEventListener('click', async () => {
  try {
    setBusy(true);
    await loadBundle();
    await refreshAbout();
    setBusy(false);
  } catch (error) {
    showError(`Reload failed: ${error.message}`);
    clearStatus();
    setBusy(false);
  }
});

errorDismiss.addEventListener('click', hideError);

window.addEventListener('beforeunload', () => {
  destroyHost();
});

try {
  setBusy(true);
  await refreshAbout();
  await loadBundle();
  setBusy(false);
} catch (error) {
  showError(`Startup failed: ${error.message}`);
  clearStatus();
  setBusy(false);
}
