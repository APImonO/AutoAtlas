/* ════════════════════════════════════════════════════════════════════════════
   AutoAtlas Studio — app.js
   Vanilla ES2020, zero dependencies. Reads GET /api/state, posts POST /api/compile,
   and falls back to window.ATLAS_DEMO (studio/demo-state.js) when the API is
   unavailable (file://, static hosting, errors). All rendering builds DOM strings
   with escaping; repository text / plan text is always treated as data.
   ════════════════════════════════════════════════════════════════════════════ */
(function () {
  'use strict';

  // ── tiny helpers ──────────────────────────────────────────────────────────
  var $ = function (sel, root) { return (root || document).querySelector(sel); };
  var $$ = function (sel, root) { return Array.prototype.slice.call((root || document).querySelectorAll(sel)); };
  var ESC_MAP = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' };
  function esc(value) { return String(value == null ? '' : value).replace(/[&<>"']/g, function (ch) { return ESC_MAP[ch]; }); }
  function icon(name, cls) { return '<svg class="ico' + (cls ? ' ' + cls : '') + '" aria-hidden="true"><use href="#i-' + name + '"></use></svg>'; }
  function byString(a, b) { return a < b ? -1 : a > b ? 1 : 0; }
  function clamp(v, lo, hi) { return Math.max(lo, Math.min(hi, v)); }
  function basename(p) { var s = String(p || ''); var i = s.lastIndexOf('/'); return i === -1 ? s : s.slice(i + 1); }
  function dirname(p) { var s = String(p || ''); var i = s.lastIndexOf('/'); return i === -1 ? '' : s.slice(0, i); }
  function topLevel(p) { var s = String(p || ''); var i = s.indexOf('/'); return i === -1 ? '.' : s.slice(0, i); }
  function shortName(p) { var s = String(p || ''); var i = s.lastIndexOf('/'); return i === -1 ? s : s.slice(i + 1); }
  function normalizeModulePath(input) {
    return String(input == null ? '' : input).trim().replace(/^mod:/, '').replace(/\\/g, '/').replace(/\/+/g, '/').replace(/^\/+|\/+$/g, '');
  }
  function nowTime(ts) {
    try { return new Date(ts).toLocaleTimeString('zh-CN', { hour12: false, hour: '2-digit', minute: '2-digit', second: '2-digit' }); }
    catch (e) { return ''; }
  }

  // ── language metadata (identity colour only; red/amber stay reserved for findings) ──
  var LANG_META = {
    ts: { short: 'TS', color: '#4c9eea', fclass: 'f-ts' },
    py: { short: 'PY', color: '#43b5a5', fclass: 'f-py' },
    jvm: { short: 'JVM', color: '#d9a441', fclass: 'f-jvm' },
    clike: { short: 'C++', color: '#c77b9b', fclass: 'f-cpp' },
    misc: { short: 'TXT', color: '#8b98a9', fclass: 'f-dir' }
  };
  function langKind(language) {
    var s = String(language || '').toLowerCase();
    if (s.indexOf('type') !== -1 || s.indexOf('javascript') !== -1 || s.indexOf('java script') !== -1) return 'ts';
    if (s.indexOf('python') !== -1) return 'py';
    if (s.indexOf('java') !== -1 || s.indexOf('kotlin') !== -1) return 'jvm';
    if (s === 'c' || s.indexOf('c ') !== -1 || s.indexOf('c++') !== -1 || s.indexOf('c/c') !== -1) return 'clike';
    return 'misc';
  }

  // ── state ──────────────────────────────────────────────────────────────────
  var state = {
    ready: false,
    loading: false,
    connection: 'loading', // api | demo | loading
    connDetail: '',
    raw: null,
    repo: '',

    selected: null,
    expanded: new Set(),
    extractSel: new Set(),
    activeFile: null,
    mode: null, // { kind: 'forbid'|'allow'|'moveFile', from?, file? }
    pendingScroll: null,
    pendingGhost: null,

    ops: [],

    tab: 'architecture', // architecture | quality | assessment | prompt:<id> | file:<path>
    promptTabs: [], // [{taskId, title}]
    fileTabs: [], // [{path}] opened source files (content lives in fileDocs)
    fileDocs: new Map(), // path -> editable document state
    rightTab: 'inspector', // inspector | plan
    rightOpen: true,
    projectOpen: true,
    bottomCollapsed: false,
    bottomHeight: 142,
    leftActive: 'architecture', // which left rail button owns the focus highlight

    plan: null, // { plan, prompts, source, signature, at }
    compiling: false,
    compileError: null,
    planScrollReset: false,

    // task-33: read-only evidence chain projection (GET /api/evidence; null when unavailable — never fabricated)
    evidence: null,
    evidenceError: '',
    evidenceLoading: false,
    evidenceAt: 0,
    evidenceRun: '', // task-35: '' = current audit bundle (no run); else selected runId → /api/evidence?run=<id>
    runs: [], // task-35: GET /api/runs items (newest first, read-only)
    runsError: '',
    runsLoading: false,
    _evIndex: null,
    _evIndexFor: null,

    problemFilter: 'all',
    focusFinding: null,
    filter: '',

    treeExpanded: new Set(),
    dragFile: null,

    _viewKey: null,
    _planRenderKey: null,
    _mountedFile: null,
    focusFileOnMount: null
  };

  var D = null;        // derived data for the loaded state
  var geomByKey = new Map(); // edge geometry for the last canvas draw
  var hoverEdgeKey = null;
  var evidenceSeq = 0; // task-33: invalidates in-flight /api/evidence when state reloads
  var runsSeq = 0; // task-35: invalidates in-flight /api/runs
  var evidenceUi = { expanded: new Set() }; // task-33: session-only collapsed/expanded evidence chain state
  var reviewDrafts = new Map(); // task-36: nodeId -> { state, note } in-memory draft (kept across module/run switches; cleared on success / state reload)
  var reviewErrors = new Map(); // task-36: nodeId -> last inline POST /api/review error (draft is kept for retry)
  var reviewSaving = null; // task-36: nodeId whose review POST is in flight (controls disabled meanwhile)
  var reviewSeq = 0; // task-36: invalidates an in-flight review completion after a full state reload
  // ── task-41 C: evidence-driven auto prompt draft / explicit apply / approval-gated auto-rewrite ──
  var autoUi = {
    seq: 0, epoch: 0, loading: false, draft: null, previewError: '',
    savingDraft: false, applying: false, savedHash: '', savedId: '', applied: null,
    approvalChecked: false, running: false, runError: '', runWarning: '', runResult: null,
    actionError: '', actionKind: '', openStep: 1,
    inputs: { agentCmd: '', maxAttempts: '2', maxTotalSeconds: '900', maxChangedFiles: '20', runCommands: false }
  };

  // ── derivation ─────────────────────────────────────────────────────────────
  function derive(raw) {
    var pm = raw.projectMap || {};
    var as = raw.assessment || {};
    var cfg = raw.config || {};
    var modules = (Array.isArray(pm.modules) ? pm.modules : []).map(function (m) {
      return {
        id: 'mod:' + m.path,
        path: m.path,
        name: m.name || shortName(m.path),
        files: Array.isArray(m.files) ? m.files.slice() : [],
        loc: Number(m.loc) || 0,
        fanIn: Number.isFinite(m.fanIn) ? m.fanIn : 0,
        fanOut: Number.isFinite(m.fanOut) ? m.fanOut : 0
      };
    });
    var files = Array.isArray(pm.files) ? pm.files : [];
    var fileByPath = new Map(files.map(function (f) { return [f.path, f]; }));
    var moduleByPath = new Map(modules.map(function (m) { return [m.path, m]; }));
    var moduleIndex = new Map(modules.map(function (m, i) { return [m.path, i]; }));

    var filesByModule = new Map();
    modules.forEach(function (m) { filesByModule.set(m.path, []); });
    files.forEach(function (f) {
      if (!filesByModule.has(f.module)) filesByModule.set(f.module, []);
      filesByModule.get(f.module).push(f);
    });
    modules.forEach(function (m) {
      if (!m.files.length) m.files = (filesByModule.get(m.path) || []).map(function (f) { return f.path; });
    });

    // aggregate module-to-module edges from resolved internal imports
    var edgeMap = new Map();
    files.forEach(function (f) {
      (Array.isArray(f.imports) ? f.imports : []).forEach(function (imp) {
        if (!imp || !imp.resolved) return;
        var target = fileByPath.get(imp.resolved);
        if (!target || target.module === f.module) return;
        if (!moduleByPath.has(f.module) || !moduleByPath.has(target.module)) return;
        var key = f.module + '\u0000' + target.module;
        var e = edgeMap.get(key);
        if (!e) {
          e = { key: key, from: f.module, to: target.module, count: 0, details: [], kind: 'normal' };
          edgeMap.set(key, e);
        }
        e.count += 1;
        e.details.push({ fromFile: f.path, toFile: imp.resolved, specifier: imp.specifier || '', line: Number(imp.line) || 0 });
      });
    });
    var edges = Array.from(edgeMap.values()).sort(function (a, b) {
      return (moduleIndex.get(a.from) - moduleIndex.get(b.from)) || (moduleIndex.get(a.to) - moduleIndex.get(b.to));
    });
    edges.forEach(function (e, i) { e.id = 'e' + i; });

    // findings: which modules do they reference (primary file + any file mentioned in evidence/fingerprint/message)
    var findings = Array.isArray(as.findings) ? as.findings.slice() : [];
    var findingById = new Map();
    var involvement = new Map(); // finding id -> { modules:Set, primary, files:Set }
    var moduleFindings = new Map();
    modules.forEach(function (m) { moduleFindings.set(m.path, []); });
    findings.forEach(function (f) {
      findingById.set(f.id, f);
      var involvedFiles = new Set();
      if (f.file) involvedFiles.add(f.file);
      var hay = [f.fingerprint, f.message, f.evidence, f.title].filter(Boolean).join('\n');
      files.forEach(function (sf) { if (hay.indexOf(sf.path) !== -1) involvedFiles.add(sf.path); });
      var mods = new Set();
      involvedFiles.forEach(function (p) {
        var sf = fileByPath.get(p);
        if (sf) { mods.add(sf.module); return; }
        var best = null;
        modules.forEach(function (m) { if ((p === m.path || p.indexOf(m.path + '/') === 0) && (!best || m.path.length > best.length)) best = m.path; });
        if (best) mods.add(best);
      });
      var primary = null;
      if (f.file) {
        var pf = fileByPath.get(f.file);
        if (pf) primary = pf.module;
      }
      involvement.set(f.id, { modules: mods, primary: primary, files: involvedFiles });
      mods.forEach(function (mp) { if (moduleFindings.has(mp)) moduleFindings.get(mp).push(f); });
    });
    var sevRank = { critical: 0, high: 1, medium: 2, low: 3, info: 4 };
    moduleFindings.forEach(function (list) {
      list.sort(function (a, b) {
        return (Number(!!b.blocking) - Number(!!a.blocking)) || ((sevRank[a.severity] == null ? 9 : sevRank[a.severity]) - (sevRank[b.severity] == null ? 9 : sevRank[b.severity])) || byString(a.id, b.id);
      });
    });
    var moduleFlags = new Map();
    modules.forEach(function (m) {
      var list = moduleFindings.get(m.path) || [];
      var blocking = list.filter(function (f) { return !!f.blocking; }).length;
      var advisory = list.length - blocking;
      if (blocking || advisory) moduleFlags.set(m.path, { level: blocking ? 'error' : 'warn', count: list.length, blocking: blocking, advisory: advisory });
    });

    // classify edges that participate in blocking findings
    edges.forEach(function (e) {
      var kind = 'normal';
      findings.forEach(function (f) {
        if (!f.blocking) return;
        var info = involvement.get(f.id);
        if (!info) return;
        if (info.modules.has(e.from) && info.modules.has(e.to)) {
          if (f.ruleId === 'boundary') kind = 'boundary';
          else if (f.ruleId === 'cycles' && kind !== 'boundary') kind = 'cycle';
        }
      });
      e.kind = kind;
    });

    // zones: top-level directory (one column per zone), preferred order ts / python / java / cpp
    var zoneMap = new Map();
    modules.forEach(function (m) {
      var key = topLevel(m.path);
      if (!zoneMap.has(key)) {
        var fs = filesByModule.get(m.path) || [];
        var lang = (fs[0] && fs[0].language) || '';
        var meta = LANG_META[langKind(lang)];
        zoneMap.set(key, { key: key, label: key === '.' ? './' : key + '/', lang: lang, langMeta: meta, modules: [] });
      }
      zoneMap.get(key).modules.push(m);
    });
    var preferred = ['ts', 'python', 'java', 'cpp'];
    var zones = Array.from(zoneMap.values()).sort(function (a, b) {
      var ia = preferred.indexOf(a.key), ib = preferred.indexOf(b.key);
      if (ia !== -1 || ib !== -1) return (ia === -1 ? 99 : ia) - (ib === -1 ? 99 : ib);
      return byString(a.key, b.key);
    });
    // card path: full path when it fits; otherwise the longest common directory prefix of the
    // zone is stripped so deep paths (e.g. java/src/main/java/com/acme/...) stay distinguishable.
    function commonDirPrefix(paths) {
      if (!paths.length) return '';
      var dirs = paths[0].split('/').slice(0, -1);
      var out = [];
      for (var i = 0; i < dirs.length; i += 1) {
        var seg = dirs[i];
        var all = paths.every(function (p) { return p.split('/')[i] === seg; });
        if (!all) break;
        out.push(seg);
      }
      return out.length ? out.join('/') + '/' : '';
    }
    zones.forEach(function (z) {
      z.loc = z.modules.reduce(function (s, m) { return s + m.loc; }, 0);
      z.shortLang = z.langMeta.short;
      var prefix = z.modules.length > 1 ? commonDirPrefix(z.modules.map(function (m) { return m.path; })) : '';
      z.modules.forEach(function (m) {
        var stripped = prefix && m.path.indexOf(prefix) === 0 ? m.path.slice(prefix.length) : m.path;
        m.cardPath = (m.path.length > 21 && stripped && stripped !== m.path) ? stripped : m.path;
      });
    });

    var stats = {
      modules: modules.length,
      files: files.length,
      sourceFiles: Number(pm.stats && pm.stats.sourceFiles) || files.filter(function (f) { return !f.isTest; }).length,
      loc: modules.reduce(function (s, m) { return s + m.loc; }, 0),
      edges: edges.length,
      findings: findings.length,
      blocking: findings.filter(function (f) { return !!f.blocking; }).length
    };

    return {
      raw: raw, pm: pm, as: as, cfg: cfg,
      repo: raw.repo || pm.repoName || 'repo',
      modules: modules, files: files, fileByPath: fileByPath, moduleByPath: moduleByPath,
      moduleIndex: moduleIndex, filesByModule: filesByModule,
      edges: edges, edgeMap: edgeMap, findings: findings, findingById: findingById,
      involvement: involvement, moduleFindings: moduleFindings, moduleFlags: moduleFlags,
      zones: zones, stats: stats,
      tree: buildTree(pm, files),
      yamlText: configToYaml(cfg),
      assessmentText: JSON.stringify(as, null, 2) + '\n'
    };
  }

  function buildTree(pm, files) {
    var root = { type: 'dir', name: pm.repoName || 'repo', path: '', children: [] };
    var dirs = new Map([['', root]]);
    function ensureDir(path) {
      if (dirs.has(path)) return dirs.get(path);
      var parentPath = dirname(path);
      var parent = ensureDir(parentPath);
      var node = { type: 'dir', name: shortName(path), path: path, children: [] };
      parent.children.push(node);
      dirs.set(path, node);
      return node;
    }
    files.forEach(function (f) {
      var parent = ensureDir(dirname(f.path));
      parent.children.push({ type: 'file', name: basename(f.path), path: f.path, module: f.module, language: f.language || '', isTest: !!f.isTest });
    });
    // data files are always rendered through state-derived views (not read from disk)
    var auto = ensureDir('.autoatlas');
    auto.children.push({ type: 'data', name: 'quality.yaml', path: '.autoatlas/quality.yaml', open: 'quality' });
    auto.children.push({ type: 'data', name: 'assessment.json', path: '.autoatlas/assessment.json', open: 'assessment' });
    function sortTree(node) {
      node.children.sort(function (a, b) {
        var ad = a.type === 'dir' ? 0 : 1, bd = b.type === 'dir' ? 0 : 1;
        if (ad !== bd) return ad - bd;
        if (a.type === 'data' && b.type === 'data') return a.open === 'quality' ? -1 : 1;
        return byString(a.name, b.name);
      });
      node.children.forEach(function (c) { if (c.type === 'dir') sortTree(c); });
    }
    sortTree(root);
    return root;
  }

  // ── YAML rendering for the read-only quality.yaml editor ───────────────────
  function yamlScalar(v) {
    var s = String(v);
    return /^[A-Za-z0-9_.-]+$/.test(s) ? s : JSON.stringify(s);
  }
  function configToYaml(cfg) {
    var c = cfg || {};
    var lines = [];
    lines.push('# .autoatlas/quality.yaml — read-only view rendered from /api/state config');
    lines.push('schemaVersion: ' + JSON.stringify(c.schemaVersion == null ? '0.2' : c.schemaVersion));
    lines.push('profile: ' + yamlScalar(c.profile == null ? 'universal' : c.profile));
    lines.push('');
    var ex = Array.isArray(c.exclude) ? c.exclude : [];
    if (!ex.length) lines.push('exclude: []');
    else { lines.push('exclude:'); ex.forEach(function (x) { lines.push('  - ' + JSON.stringify(x)); }); }
    lines.push('');
    lines.push('thresholds:');
    lines.push('  maxFileLines: ' + Number(c.thresholds && c.thresholds.maxFileLines != null ? c.thresholds.maxFileLines : 400));
    lines.push('');
    lines.push('architecture:');
    var bs = Array.isArray(c.architecture && c.architecture.boundaries) ? c.architecture.boundaries : [];
    if (!bs.length) lines.push('  boundaries: []');
    else {
      lines.push('  boundaries:');
      bs.forEach(function (b) {
        lines.push('    - id: ' + yamlScalar(b.id == null ? '' : b.id));
        lines.push('      from: ' + JSON.stringify(b.from == null ? '' : b.from));
        lines.push('      deny: [' + (Array.isArray(b.deny) ? b.deny : []).map(function (d) { return JSON.stringify(d); }).join(', ') + ']');
        if (b.message != null) lines.push('      message: ' + JSON.stringify(b.message));
      });
    }
    lines.push('');
    lines.push('gates:');
    var g = c.gates || {};
    ['cycles', 'boundary', 'unresolvedImport', 'largeFile', 'secret', 'moduleWithoutTests'].forEach(function (k) {
      lines.push('  ' + k + ': ' + yamlScalar(g[k] == null ? 'off' : g[k]));
    });
    lines.push('');
    return lines.join('\n');
  }

  // ── pending-op helpers ──────────────────────────────────────────────────────
  function opsSig() { try { return JSON.stringify(state.ops); } catch (e) { return ''; } }
  function pairKey(from, to) { return from + '\u0000' + to; }
  function planIsStale() {
    if (!state.plan) return false;
    return state.plan.signature !== opsSig() || !!state.compileError;
  }

  function analyzeOps() {
    var forbid = new Map(), allow = new Map(), moves = new Map(), renames = new Map(), locks = new Set(), extracts = [], extractByFile = new Map();
    state.ops.forEach(function (op, idx) {
      if (!op || typeof op !== 'object') return;
      if (op.type === 'forbidEdge') forbid.set(pairKey(op.from, op.to), idx);
      else if (op.type === 'allowEdge') allow.set(pairKey(op.from, op.to), idx);
      else if (op.type === 'moveFile') moves.set(op.file, op.toModule);
      else if (op.type === 'renameModule') renames.set(op.from, op.to);
      else if (op.type === 'extractModule') {
        extracts.push({ op: op, index: idx });
        (op.files || []).forEach(function (f) { extractByFile.set(f, op.module); });
      } else if (op.type === 'lockContract') locks.add(op.module);
    });
    return { forbid: forbid, allow: allow, moves: moves, renames: renames, locks: locks, extracts: extracts, extractByFile: extractByFile };
  }
  function opKind(op) {
    switch (op.type) {
      case 'forbidEdge': return 'forbid';
      case 'allowEdge': return 'allow';
      case 'moveFile': return 'move';
      case 'renameModule': return 'rename';
      case 'extractModule': return 'extract';
      case 'lockContract': return 'lock';
      default: return 'move';
    }
  }
  function opIconName(op) {
    switch (op.type) {
      case 'forbidEdge': return 'ban';
      case 'allowEdge': return 'arrow-right';
      case 'moveFile': return 'arrow-right';
      case 'renameModule': return 'pencil';
      case 'extractModule': return 'extract';
      case 'lockContract': return 'lock';
      default: return 'pencil';
    }
  }
  function opText(op) {
    switch (op.type) {
      case 'forbidEdge': return '禁止 <code>' + esc(op.from) + '</code> <span class="pd-arrow">→</span> <code>' + esc(op.to) + '</code> 的依赖';
      case 'allowEdge': return '允许 <code>' + esc(op.from) + '</code> <span class="pd-arrow">→</span> <code>' + esc(op.to) + '</code> 的依赖';
      case 'moveFile': return '将 <code class="pd-file">' + esc(op.file) + '</code> <span class="pd-arrow">→</span> 移入 <code>' + esc(op.toModule) + '</code>';
      case 'renameModule': return '将模块 <code>' + esc(op.from) + '</code> 重命名为 <code>' + esc(op.to) + '</code>';
      case 'extractModule': return '抽取新模块 <code>' + esc(op.module) + '</code>（' + (op.files || []).length + ' 个文件）';
      case 'lockContract': return '锁定 <code>' + esc(op.module) + '</code> 的公共契约';
      default: return esc(JSON.stringify(op));
    }
  }
  function opPlain(op) {
    switch (op.type) {
      case 'forbidEdge': return '禁止 ' + op.from + ' → ' + op.to + ' 的依赖';
      case 'allowEdge': return '允许 ' + op.from + ' → ' + op.to + ' 的依赖';
      case 'moveFile': return '将 ' + op.file + ' 移入 ' + op.toModule;
      case 'renameModule': return '将 ' + op.from + ' 重命名为 ' + op.to;
      case 'extractModule': return '抽取新模块 ' + op.module + '（' + (op.files || []).length + ' 个文件）';
      case 'lockContract': return '锁定 ' + op.module + ' 的公共契约';
      default: return '结构操作';
    }
  }
  function opKindIcon(kind) {
    return kind === 'forbid' ? 'ban' : kind === 'allow' ? 'arrow-right' : kind === 'move' ? 'arrow-right' : kind === 'rename' ? 'pencil' : kind === 'extract' ? 'extract' : kind === 'lock' ? 'lock' : 'pencil';
  }

  // ── toasts + clipboard ─────────────────────────────────────────────────────
  var toastSeq = 0;
  function showToast(message, kind) {
    kind = kind || 'info';
    var host = $('#toasts');
    if (!host) return;
    var el = document.createElement('div');
    el.className = 'toast is-' + kind;
    el.dataset.toast = String(++toastSeq);
    var ic = kind === 'error' ? 'error-fill' : kind === 'success' ? 'check' : kind === 'warn' ? 'warning-fill' : 'info';
    el.innerHTML = icon(ic) + '<span class="toast-text">' + esc(message) + '</span>';
    host.appendChild(el);
    while (host.children.length > 2) host.removeChild(host.firstElementChild);
    setTimeout(function () {
      el.classList.add('is-leaving');
      setTimeout(function () { if (el.parentNode) el.parentNode.removeChild(el); }, 220);
    }, kind === 'error' ? 4400 : 2300);
  }
  async function copyText(text, okMessage) {
    text = String(text == null ? '' : text);
    var ok = false;
    try {
      if (navigator.clipboard && window.isSecureContext) { await navigator.clipboard.writeText(text); ok = true; }
    } catch (e) { ok = false; }
    if (!ok) {
      try {
        var ta = document.createElement('textarea');
        ta.value = text;
        ta.setAttribute('readonly', '');
        ta.style.position = 'fixed'; ta.style.left = '-9999px'; ta.style.top = '0';
        document.body.appendChild(ta);
        ta.select();
        ok = document.execCommand('copy');
        document.body.removeChild(ta);
      } catch (e2) { ok = false; }
    }
    if (ok) showToast(okMessage || '已复制到剪贴板', 'success');
    else showToast('无法写入剪贴板，请手动选择文本后复制。', 'error');
    return ok;
  }

  // ── pending operations (all generated ops carry ONLY the contract fields) ───
  function afterOpsChanged() {
    state.rightTab = 'inspector';
    state.rightOpen = true;
    renderAll();
  }
  function addEdgeOp(kind, from, to) {
    if (!from || !to) return false;
    if (from === to) { showToast('来源与目标不能是同一个模块。', 'warn'); return false; }
    var type = kind === 'forbid' ? 'forbidEdge' : 'allowEdge';
    var sameIdx = -1;
    for (var i = 0; i < state.ops.length; i += 1) {
      var o = state.ops[i];
      if ((o.type === 'forbidEdge' || o.type === 'allowEdge') && o.from === from && o.to === to) { sameIdx = i; break; }
    }
    if (sameIdx >= 0 && state.ops[sameIdx].type === type) {
      showToast('这个操作已经在待确认列表中了。', 'info');
      return false;
    }
    if (sameIdx >= 0) {
      state.ops[sameIdx] = { type: type, from: from, to: to };
      showToast('已改为' + (type === 'forbidEdge' ? '禁止' : '允许') + ' ' + from + ' → ' + to + ' 的依赖。', 'success');
    } else {
      state.ops.push({ type: type, from: from, to: to });
      showToast('已添加：' + (type === 'forbidEdge' ? '禁止' : '允许') + ' ' + from + ' → ' + to + ' 的依赖。', 'success');
    }
    return true;
  }
  function addMoveFile(file, toModule) {
    var f = D.fileByPath.get(file);
    if (!f) { showToast('文件不在 projectMap 中：' + file, 'error'); return false; }
    if (f.module === toModule) { showToast('文件已经在这个模块中，请选择其他模块。', 'warn'); return false; }
    if (!D.moduleByPath.has(toModule)) { showToast('目标模块不存在：' + toModule, 'error'); return false; }
    // a file can only have one pending destination: pull it out of pending extracts and old moves
    var next = [];
    state.ops.forEach(function (op) {
      if (op.type === 'moveFile' && op.file === file) return;
      if (op.type === 'extractModule' && (op.files || []).indexOf(file) !== -1) {
        var rest = op.files.filter(function (f) { return f !== file; });
        if (rest.length) next.push({ type: 'extractModule', module: op.module, files: rest });
        return;
      }
      next.push(op);
    });
    next.push({ type: 'moveFile', file: file, toModule: toModule });
    state.ops = next;
    showToast('已添加：' + file + ' → 移入 ' + toModule + '（待编译）。', 'success');
    return true;
  }
  function addExtractModule(modulePath, files) {
    var chosen = files.slice().sort(byString);
    var chosenSet = new Set(chosen);
    var next = [];
    state.ops.forEach(function (op) {
      if (op.type === 'moveFile' && chosenSet.has(op.file)) return;
      if (op.type === 'extractModule') {
        var rest = (op.files || []).filter(function (f) { return !chosenSet.has(f); });
        if (rest.length === 0) return;
        if (rest.length !== (op.files || []).length) { next.push({ type: 'extractModule', module: op.module, files: rest }); return; }
      }
      next.push(op);
    });
    next.push({ type: 'extractModule', module: modulePath, files: chosen });
    state.ops = next;
    state.extractSel.clear();
    state.pendingGhost = modulePath;
    showToast('已添加：抽取新模块 ' + modulePath + '（' + chosen.length + ' 个文件）。', 'success');
  }
  function addRenameModule(from, to) {
    for (var i = 0; i < state.ops.length; i += 1) {
      if (state.ops[i].type === 'renameModule' && state.ops[i].from === from) {
        state.ops[i] = { type: 'renameModule', from: from, to: to };
        showToast('已更新：将模块 ' + from + ' 重命名为 ' + to + '。', 'success');
        return;
      }
    }
    state.ops.push({ type: 'renameModule', from: from, to: to });
    showToast('已添加：将模块 ' + from + ' 重命名为 ' + to + '。', 'success');
  }
  function toggleLockFor(path) {
    if (!path || !D.moduleByPath.has(path)) return;
    var idx = -1;
    for (var i = 0; i < state.ops.length; i += 1) {
      if (state.ops[i].type === 'lockContract' && state.ops[i].module === path) { idx = i; break; }
    }
    if (idx >= 0) {
      state.ops.splice(idx, 1);
      showToast('已取消对 ' + path + ' 的契约锁定。', 'info');
    } else {
      state.ops.push({ type: 'lockContract', module: path });
      showToast('已添加：锁定 ' + path + ' 的公共契约（写入所有任务的不变量）。', 'success');
      state.selected = path;
      state.focusFinding = null;
      state.activeFile = null;
    }
    state.rightTab = 'inspector';
    state.rightOpen = true;
    renderAll();
  }
  function removeOpAt(idx) {
    if (idx < 0 || idx >= state.ops.length) return;
    var removed = state.ops.splice(idx, 1)[0];
    showToast('已移除：' + opPlain(removed), 'info');
    renderAll();
  }
  function undoOp() {
    if (!state.ops.length) { showToast('没有可撤销的待确认变更。', 'info'); return; }
    var removed = state.ops.pop();
    showToast('已撤销：' + opPlain(removed), 'info');
    renderAll();
  }
  function clearOps() {
    if (!state.ops.length) { showToast('没有待确认变更。', 'info'); return; }
    var n = state.ops.length;
    state.ops = [];
    showToast('已清空 ' + n + ' 项待确认变更。', 'info');
    renderAll();
  }

  // ── validation for dialogs ─────────────────────────────────────────────────
  function validateModuleTarget(rawValue, opts) {
    var value = normalizeModulePath(rawValue);
    if (!value) return { ok: false, value: value, error: '请输入模块路径。' };
    if (value === '.' || value.indexOf('..') !== -1 && value.split('/').some(function (s) { return s === '..'; })) {
      return { ok: false, value: value, error: '模块路径不能包含 "." 或 ".." 段。' };
    }
    if (/[\s"'<>|?*:]/.test(value)) return { ok: false, value: value, error: '模块路径不能包含空白或 < > " | ? * : 等字符。' };
    if (value.split('/').some(function (s) { return !s || s === '.' || s === '..'; })) return { ok: false, value: value, error: '模块路径不能有空段或 . / .. 段。' };
    if (D.moduleByPath.has(value)) return { ok: false, value: value, error: '已存在模块 “' + value + '”，请换一个路径。' };
    if (opts.kind === 'rename' && value === opts.from) return { ok: false, value: value, error: '新路径与原路径相同。' };
    for (var i = 0; i < state.ops.length; i += 1) {
      var op = state.ops[i];
      if (op.type === 'extractModule' && op.module === value) return { ok: false, value: value, error: '与待提取的新模块路径 “' + value + '” 冲突。' };
      if (op.type === 'renameModule' && op.to === value) {
        if (!(opts.kind === 'rename' && op.from === opts.from)) return { ok: false, value: value, error: '与另一个待重命名模块的目标路径 “' + value + '” 冲突。' };
      }
    }
    return { ok: true, value: value, error: '' };
  }

  // ── selection & modes ───────────────────────────────────────────────────────
  function pickDefaultModule() {
    if (!D || !D.modules.length) return null;
    for (var zi = 0; zi < D.zones.length; zi += 1) {
      var best = null, bestN = 0;
      D.zones[zi].modules.forEach(function (m) {
        var f = D.moduleFlags.get(m.path);
        var n = f ? f.blocking : 0;
        if (n > bestN) { bestN = n; best = m.path; }
      });
      if (best) return best;
    }
    return D.modules[0].path;
  }
  function selectModule(path, opts) {
    opts = opts || {};
    if (!D || !D.moduleByPath.has(path)) return;
    state.selected = path;
    state.tab = 'architecture';
    state.leftActive = opts.leftActive || 'architecture';
    if (opts.expand) state.expanded.add(path);
    state.activeFile = opts.activeFile || null;
    state.focusFinding = opts.findingId || null;
    state.mode = null;
    state.pendingScroll = opts.scroll === false ? null : path;
    renderAll();
  }
  function selectFinding(fid) {
    if (!D) return;
    var f = D.findingById.get(fid);
    if (!f) return;
    var info = D.involvement.get(fid);
    var mod = info && (info.primary || Array.from(info.modules)[0]);
    state.focusFinding = fid;
    state.tab = 'architecture';
    state.leftActive = 'architecture';
    state.mode = null;
    state.rightTab = 'inspector';
    state.rightOpen = true;
    if (mod && D.moduleByPath.has(mod)) {
      state.selected = mod;
      state.pendingScroll = mod;
      state.activeFile = (f.file && D.fileByPath.get(f.file) && D.fileByPath.get(f.file).module === mod) ? f.file : null;
    }
    renderAll();
  }
  function toggleFinding(fid) {
    state.focusFinding = state.focusFinding === fid ? null : fid;
    renderAll();
  }
  function toggleExpand(path) {
    if (!D || !D.moduleByPath.has(path)) return;
    if (state.expanded.has(path)) state.expanded.delete(path); else state.expanded.add(path);
    renderAll();
  }
  function toggleFileCheck(file, checked) {
    if (checked) state.extractSel.add(file); else state.extractSel.delete(file);
    renderAll();
  }
  function armEdgeMode(kind, fromPath) {
    if (!D) return;
    var from = fromPath || state.selected;
    if (!from || !D.moduleByPath.has(from)) { showToast('先在画布上选择一个模块。', 'warn'); return; }
    if (state.mode && state.mode.kind === kind && state.mode.from === from) { state.mode = null; renderAll(); return; }
    state.selected = from;
    state.focusFinding = null;
    state.activeFile = null;
    state.mode = { kind: kind, from: from };
    state.rightTab = 'inspector';
    state.rightOpen = true;
    closePopups();
    hideEdgeTip();
    renderAll();
  }
  function armMoveMode(file) {
    var f = D && D.fileByPath.get(file);
    if (!f) return;
    state.selected = f.module;
    state.focusFinding = null;
    state.activeFile = null;
    state.mode = { kind: 'moveFile', file: file, from: f.module };
    state.rightTab = 'inspector';
    state.rightOpen = true;
    closePopups();
    hideEdgeTip();
    renderAll();
  }
  function cancelMode() {
    if (!state.mode) return;
    state.mode = null;
    renderAll();
  }
  function onCardActivate(path) {
    if (!D || !D.moduleByPath.has(path)) return;
    state.leftActive = 'architecture';
    if (state.mode) {
      var m = state.mode;
      if (m.kind === 'forbid' || m.kind === 'allow') {
        if (path === m.from) { showToast('请选择另一个模块作为目标。', 'warn'); return; }
        addEdgeOp(m.kind, m.from, path);
        state.mode = null;
        state.rightTab = 'inspector';
        state.rightOpen = true;
        renderAll();
        return;
      }
      if (m.kind === 'moveFile') {
        var f = D.fileByPath.get(m.file);
        if (!f) { state.mode = null; renderAll(); return; }
        if (path === f.module) { showToast('文件已经在这个模块中，请选择其他模块。', 'warn'); return; }
        addMoveFile(m.file, path);
        state.mode = null;
        state.rightTab = 'inspector';
        state.rightOpen = true;
        renderAll();
        return;
      }
    }
    selectModule(path);
  }

  // ── view / panel toggles ───────────────────────────────────────────────────
  function setTab(id) {
    if (!D || id === state.tab) return;
    id = String(id);
    if (id.indexOf('prompt:') === 0 && !state.promptTabs.some(function (t) { return t.taskId === id.slice(7); })) return;
    if (id.indexOf('file:') === 0 && !state.fileTabs.some(function (t) { return t.path === id.slice(5); })) return;
    stashFileEditorState();
    state.tab = id;
    if (id.indexOf('file:') === 0) {
      var fp = id.slice(5);
      var ff = D.fileByPath.get(fp);
      if (ff) { state.activeFile = fp; state.selected = ff.module; }
      state.focusFileOnMount = fp;
    }
    if (id === 'architecture') state.leftActive = 'architecture';
    state.mode = null;
    closePopups();
    hideEdgeTip();
    renderAll();
  }
  function openPrompt(taskId) {
    if (!state.plan) return;
    var t = (state.plan.plan.tasks || []).filter(function (x) { return x.id === taskId; })[0];
    if (!t) return;
    if (!state.promptTabs.some(function (x) { return x.taskId === taskId; })) state.promptTabs.push({ taskId: taskId, title: t.title || taskId });
    state.tab = 'prompt:' + taskId;
    state.mode = null;
    closePopups();
    hideEdgeTip();
    renderAll();
  }
  function closePromptTab(taskId) {
    state.promptTabs = state.promptTabs.filter(function (t) { return t.taskId !== taskId; });
    if (state.tab === 'prompt:' + taskId) state.tab = 'architecture';
    renderAll();
  }
  function setRightTab(tab) {
    state.rightTab = tab;
    state.rightOpen = true;
    renderAll();
  }
  function toggleProject() {
    state.projectOpen = !state.projectOpen;
    state.leftActive = state.projectOpen ? 'project' : 'architecture';
    renderAll();
  }
  function toggleProblems() {
    state.bottomCollapsed = !state.bottomCollapsed;
    state.leftActive = !state.bottomCollapsed ? 'problems' : 'architecture';
    renderAll();
  }
  function openInspectorPanel() { state.rightOpen = true; state.rightTab = 'inspector'; renderAll(); }
  function openPlanTab() { state.rightOpen = true; state.rightTab = 'plan'; renderAll(); }
  function handleRail(name) {
    if (name === 'project') {
      // open but not focused -> focus it; already focused -> hide; closed -> show
      if (!state.projectOpen) { state.projectOpen = true; state.leftActive = 'project'; }
      else if (state.leftActive !== 'project') { state.leftActive = 'project'; }
      else { state.projectOpen = false; state.leftActive = 'architecture'; }
      renderAll();
    }
    else if (name === 'architecture') {
      state.leftActive = 'architecture';
      if (state.tab === 'architecture') renderAll(); else setTab('architecture');
    }
    else if (name === 'problems') {
      if (state.bottomCollapsed) { state.bottomCollapsed = false; state.leftActive = 'problems'; }
      else if (state.leftActive !== 'problems') { state.leftActive = 'problems'; }
      else { state.bottomCollapsed = true; state.leftActive = 'architecture'; }
      renderAll();
    }
    else if (name === 'inspector') {
      if (state.rightOpen && state.rightTab === 'inspector') { state.rightOpen = false; renderAll(); }
      else { state.rightOpen = true; state.rightTab = 'inspector'; renderAll(); }
    } else if (name === 'plan') {
      if (state.rightOpen && state.rightTab === 'plan') { state.rightOpen = false; renderAll(); }
      else { state.rightOpen = true; state.rightTab = 'plan'; renderAll(); }
    }
  }
  function openBlockingProblems() {
    if (!D) { return; }
    state.bottomCollapsed = false;
    state.leftActive = 'problems';
    state.problemFilter = D.findings.some(function (f) { return !!f.blocking; }) ? 'blocking' : 'all';
    renderAll();
  }
  function collapseAllTree() {
    state.leftActive = 'project';
    state.treeExpanded = new Set(['']);
    persistTreeExpanded();
    renderAll();
  }
  function toggleTreeDir(path) {
    state.leftActive = 'project';
    if (state.treeExpanded.has(path)) state.treeExpanded.delete(path); else state.treeExpanded.add(path);
    persistTreeExpanded();
    renderAll();
  }
  function clearFilter() {
    state.filter = '';
    var input = $('#module-search');
    if (input) input.value = '';
    renderAll();
  }

  // ── compile ────────────────────────────────────────────────────────────────
  async function compile() {
    if (!D || state.compiling) return;
    closePopups(); hideEdgeTip();
    state.mode = null;
    var ops = state.ops.map(function (op) { return JSON.parse(JSON.stringify(op)); });
    var signature = JSON.stringify(ops);
    var source = state.connection === 'api' ? 'api' : 'mock';
    state.compiling = true;
    state.compileError = null;
    renderAll();
    var result = null, errorMsg = null;
    try {
      if (state.connection === 'api') {
        var res = await fetch('/api/compile', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json', 'Accept': 'application/json' },
          body: JSON.stringify({ ops: ops })
        });
        var data = null;
        try { data = await res.json(); } catch (e) { data = null; }
        if (!res.ok) {
          var msg = data && (data.error || data.message);
          throw new Error(msg ? String(msg) + '（HTTP ' + res.status + '）' : 'HTTP ' + res.status + (res.statusText ? ' ' + res.statusText : ''));
        }
        if (!data || !data.plan || !Array.isArray(data.plan.tasks) || !Array.isArray(data.prompts)) {
          throw new Error('响应格式不符合约定：缺少 plan.tasks 或 prompts。');
        }
        result = { plan: data.plan, prompts: data.prompts };
      } else {
        if (!window.ATLAS_DEMO || typeof window.ATLAS_DEMO.compile !== 'function') throw new Error('离线演示不可用：window.ATLAS_DEMO.compile 不存在。');
        await new Promise(function (resolve) { setTimeout(resolve, 300); });
        var mock = window.ATLAS_DEMO.compile(state.raw || window.ATLAS_DEMO.state, ops);
        if (!mock || !mock.plan || !Array.isArray(mock.plan.tasks)) throw new Error('离线 mock 编译没有返回有效的 plan。');
        result = { plan: mock.plan, prompts: Array.isArray(mock.prompts) ? mock.prompts : [] };
      }
    } catch (err) {
      errorMsg = err && err.message ? err.message : String(err);
    }
    state.compiling = false;
    if (errorMsg) {
      state.compileError = errorMsg;
      state.rightTab = 'plan';
      state.rightOpen = true;
      renderAll();
      showToast('编译失败：' + errorMsg, 'error');
      return;
    }
    state.compileError = null;
    state.plan = {
      plan: result.plan,
      prompts: result.prompts,
      source: source,
      signature: signature,
      at: Date.now()
    };
    state.planScrollReset = true;
    var validIds = new Set((result.plan.tasks || []).map(function (t) { return t.id; }));
    state.promptTabs = state.promptTabs.filter(function (t) { return validIds.has(t.taskId); });
    if (state.tab.indexOf('prompt:') === 0 && !validIds.has(state.tab.slice(7))) state.tab = 'architecture';
    state.rightTab = 'plan';
    state.rightOpen = true;
    renderAll();
    var tc = (result.plan.tasks || []).length, wc = (Array.isArray(result.plan.warnings) ? result.plan.warnings.length : 0);
    showToast('编译完成：' + tc + ' 个任务 · ' + wc + ' 条提示' + (source === 'mock' ? '（离线模拟）' : ''), 'success');
    if (source !== 'mock') reloadEvidenceAndRuns({ silent: true }); // task-33/35: best-effort refresh after compile (evidence + runs listing)
  }
  function openPromptByTab() {
    var active = document.activeElement;
    if (active && active.classList && active.classList.contains('etab')) {
      // no-op helper kept for keyboard handlers
    }
  }

  // ── dialogs ────────────────────────────────────────────────────────────────
  function setFieldError(prefix, msg) {
    var errEl = $('#' + prefix + '-error');
    var input = $('#' + prefix + '-input');
    if (!errEl || !input) return;
    if (msg) {
      errEl.textContent = msg;
      errEl.hidden = false;
      input.classList.add('is-invalid');
      input.setAttribute('aria-invalid', 'true');
    } else {
      errEl.hidden = true;
      errEl.textContent = '';
      input.classList.remove('is-invalid');
      input.removeAttribute('aria-invalid');
    }
  }
  function openRenameDialog(path) {
    if (!D) return;
    var p = path || state.selected;
    if (!p || !D.moduleByPath.has(p)) { showToast('先在画布上选择一个模块。', 'warn'); return; }
    var dlg = $('#dlg-rename');
    dlg.dataset.from = p;
    $('#rename-current').textContent = p;
    var input = $('#rename-input');
    input.value = analyzeOps().renames.get(p) || p;
    setFieldError('rename', '');
    if (!dlg.open) dlg.showModal();
    setTimeout(function () { try { input.focus(); input.select(); } catch (e) {} }, 20);
  }
  function suggestExtractPath() {
    var files = Array.from(state.extractSel).sort(byString);
    var zone = 'module';
    if (files.length) {
      var f = D.fileByPath.get(files[0]);
      if (f) zone = topLevel(f.module);
      if (zone === '.') zone = 'root';
    }
    var base = zone + '/extracted';
    var candidate = base, n = 2;
    function taken(p) {
      if (D.moduleByPath.has(p)) return true;
      return state.ops.some(function (o) { return o.type === 'extractModule' && o.module === p; });
    }
    while (taken(candidate)) { candidate = base + '-' + n; n += 1; }
    return candidate;
  }
  function openExtractDialog() {
    if (!D) return;
    var files = Array.from(state.extractSel).sort(byString);
    if (!files.length) { showToast('先在画布上展开模块并勾选要提取的文件。', 'warn'); return; }
    var dlg = $('#dlg-extract');
    $('#extract-count').textContent = '（' + files.length + '）';
    $('#extract-files').innerHTML = files.map(function (f) {
      return '<li>' + icon('file') + '<span>' + esc(f) + '</span></li>';
    }).join('');
    var input = $('#extract-input');
    input.value = suggestExtractPath();
    setFieldError('extract', '');
    if (!dlg.open) dlg.showModal();
    setTimeout(function () { try { input.focus(); input.select(); } catch (e) {} }, 20);
  }
  function openHelp() {
    var dlg = $('#dlg-help');
    if (!dlg.open) dlg.showModal();
  }
  function initDialogs() {
    $$('dialog').forEach(function (dlg) {
      dlg.addEventListener('click', function (e) {
        if (e.target !== dlg) return;
        if (dlg.id === 'dlg-rewrite' && rewriteState.busy) return; // backdrop must not dismiss a running rewrite
        if (dlg.id === 'dlg-conflict' && conflictState && conflictState.busy) return;
        if (dlg.id === 'dlg-history' && historyState && historyState.busy) return;
        dlg.close();
      });
      $$('[data-dialog-close]', dlg).forEach(function (btn) {
        btn.addEventListener('click', function () {
          if (dlg.id === 'dlg-rewrite' && rewriteState.busy) return; // disabled buttons + defensive guard
          if (dlg.id === 'dlg-conflict' && conflictState && conflictState.busy) return;
          if (dlg.id === 'dlg-history' && historyState && historyState.busy) return;
          dlg.close();
        });
      });
    });
    $('#rename-form').addEventListener('submit', function (e) {
      e.preventDefault();
      var dlg = $('#dlg-rename');
      var from = dlg.dataset.from || '';
      var input = $('#rename-input');
      var res = validateModuleTarget(input.value, { kind: 'rename', from: from });
      if (!res.ok) { setFieldError('rename', res.error); input.focus(); return; }
      addRenameModule(from, res.value);
      dlg.close();
      state.rightTab = 'inspector';
      state.rightOpen = true;
      state.selected = from;
      state.focusFinding = null;
      renderAll();
    });
    $('#extract-form').addEventListener('submit', function (e) {
      e.preventDefault();
      var files = Array.from(state.extractSel).sort(byString);
      if (!files.length) { setFieldError('extract', '没有已选文件，请关闭对话框重新勾选。'); return; }
      var input = $('#extract-input');
      var res = validateModuleTarget(input.value, { kind: 'extract' });
      if (!res.ok) { setFieldError('extract', res.error); input.focus(); return; }
      var dlg = $('#dlg-extract');
      addExtractModule(res.value, files);
      dlg.close();
      state.rightTab = 'inspector';
      state.rightOpen = true;
      renderAll();
    });
    $('#rename-input').addEventListener('input', function () { setFieldError('rename', ''); });
    $('#extract-input').addEventListener('input', function () { setFieldError('extract', ''); });
    var aboutHelp = $('#about-open-help');
    if (aboutHelp) aboutHelp.addEventListener('click', function () {
      var about = $('#dlg-about');
      if (about && about.open) about.close();
      openHelp();
    });
  }

  // ── editable source files (GET/POST /api/file) ──────────────────────────────
  var pendingClosePath = null;

  function fileDocIsDirty(doc) { return !!doc && doc.status === 'ready' && doc.content !== doc.savedContent; }
  function dirtyFileCount() {
    var n = 0;
    state.fileDocs.forEach(function (d) { if (fileDocIsDirty(d)) n += 1; });
    return n;
  }
  function formatBytes(n) {
    n = Number(n) || 0;
    if (n < 1024) return n + ' B';
    if (n < 1048576) return (n / 1024).toFixed(n < 10240 ? 1 : 0) + ' KB';
    return (n / 1048576).toFixed(2) + ' MB';
  }
  function countFileLines(text) { return String(text == null ? '' : text).split('\n').length; }
  function fileTabLabel(path) {
    var b = basename(path);
    var same = state.fileTabs.filter(function (t) { return basename(t.path) === b; }).length > 1;
    if (!same) return b;
    var parent = shortName(dirname(path));
    return parent ? parent + '/' + b : b;
  }
  function updateDocTitle() {
    var active = state.tab.indexOf('file:') === 0 ? state.tab.slice(5) : null;
    var dirty = dirtyFileCount();
    document.title = (dirty ? '● ' : '') + state.repo + (active ? ' — ' + basename(active) : '') + ' · AutoAtlas Studio';
  }
  function createFileDoc(path) {
    return {
      path: path, status: 'loading', content: '', savedContent: '', savedHash: null, bytes: 0,
      error: '', saveError: '', saving: false, loadSeq: 0, rev: 0, lastBackup: null,
      selStart: 0, selEnd: 0, scrollTop: 0, scrollLeft: 0, _lastLineCount: 0
    };
  }
  function markDocOffline(doc) {
    doc.status = 'unavailable';
    doc.error = '离线演示模式没有 /api/file：无法读取或保存真实源文件。';
    doc.rev += 1;
  }
  async function loadFileDoc(doc) {
    if (!doc || state.fileDocs.get(doc.path) !== doc) return;
    var seq = ++doc.loadSeq;
    if (state.connection !== 'api') {
      markDocOffline(doc);
      if (state.tab === 'file:' + doc.path) renderAll(); else renderTabs();
      return;
    }
    doc.status = 'loading'; doc.error = ''; doc.saveError = ''; doc.saving = false; doc.rev += 1;
    if (state.tab === 'file:' + doc.path) renderAll(); else renderTabs();
    try {
      var res = await fetch('/api/file?path=' + encodeURIComponent(doc.path), { headers: { Accept: 'application/json' }, cache: 'no-store' });
      var data = null;
      try { data = await res.json(); } catch (e) { data = null; }
      if (seq !== doc.loadSeq || state.fileDocs.get(doc.path) !== doc) return;
      if (!res.ok) throw new Error((data && data.error) ? String(data.error) : ('HTTP ' + res.status));
      if (!data || typeof data.content !== 'string') throw new Error('响应格式不符合约定：缺少 content');
      doc.content = data.content;
      doc.savedContent = data.content;
      doc.savedHash = (typeof data.hash === 'string' && data.hash) ? data.hash : null;
      doc.bytes = Number.isFinite(data.bytes) ? data.bytes : new Blob([data.content]).size;
      doc.status = 'ready'; doc.error = ''; doc.saveError = '';
      doc.selStart = 0; doc.selEnd = 0; doc.scrollTop = 0; doc.scrollLeft = 0;
      doc.rev += 1;
    } catch (err) {
      if (seq !== doc.loadSeq || state.fileDocs.get(doc.path) !== doc) return;
      doc.status = 'error';
      doc.error = (err && err.message) ? err.message : String(err);
      doc.rev += 1;
    }
    renderAll();
  }
  function stashFileEditorState() {
    var ta = $('#file-textarea');
    if (!ta) return;
    var m = state._mountedFile;
    if (!m) return;
    var doc = state.fileDocs.get(m.path);
    if (!doc) return;
    doc.selStart = ta.selectionStart; doc.selEnd = ta.selectionEnd;
    doc.scrollTop = ta.scrollTop; doc.scrollLeft = ta.scrollLeft;
  }
  function syncGutterScroll(ta) {
    var g = $('#file-gutter-inner');
    if (g) g.style.transform = 'translateY(' + (-ta.scrollTop) + 'px)';
  }
  function buildFileGutter(ta) {
    var g = $('#file-gutter-inner');
    if (!g) return;
    var n = countFileLines(ta.value);
    var out = '';
    for (var i = 1; i <= n; i += 1) out += i + '\n';
    g.textContent = out;
    syncGutterScroll(ta);
  }
  function insertAtCursor(ta, text) {
    var ok = false;
    try { ok = document.execCommand('insertText', false, text); } catch (e) { ok = false; }
    if (!ok) {
      var s = ta.selectionStart, e2 = ta.selectionEnd;
      ta.setRangeText(text, s, e2, 'end');
      ta.dispatchEvent(new Event('input', { bubbles: true }));
    }
  }
  function bindFileTextarea(ta, path, doc) {
    ta.addEventListener('input', function () {
      doc.content = ta.value;
      var now = countFileLines(ta.value);
      if (doc._lastLineCount !== now) { doc._lastLineCount = now; buildFileGutter(ta); } else { syncGutterScroll(ta); }
      refreshFileChrome(path);
      if (findState.open && findState.path === path) findRefreshAfterTextareaInput();
    });
    ta.addEventListener('scroll', function () {
      syncGutterScroll(ta);
      doc.scrollTop = ta.scrollTop; doc.scrollLeft = ta.scrollLeft;
      if (findState.open) findUpdateHit();
    });
    ta.addEventListener('keydown', function (e) {
      if (e.key === 'Tab' && !e.shiftKey && !e.ctrlKey && !e.metaKey && !e.altKey) {
        e.preventDefault();
        insertAtCursor(ta, '  ');
      }
    });
    ta.addEventListener('blur', function () { stashFileEditorState(); });
  }
  function refreshFileChrome(path) {
    if (!D) return;
    renderTabs();
    renderBreadcrumb();
    if (state.tab === 'file:' + path) {
      renderFileToolbar(path);
      renderFileBanner(path);
    }
    updateDocTitle();
  }
  function renderFileToolbar(path) {
    var el = $('#file-toolbar');
    if (!el) return;
    var doc = state.fileDocs.get(path);
    var f = D.fileByPath.get(path);
    var ready = !!doc && doc.status === 'ready';
    var dirty = fileDocIsDirty(doc);
    var k = langKind(f ? f.language : '');
    var lines = ready ? countFileLines(doc.content) : 0;
    var stateHtml = '';
    if (ready) stateHtml = dirty
      ? '<span class="ft-state is-dirty" title="有未保存的更改"><span class="dirty-dot"></span>未保存</span>'
      : '<span class="ft-state is-clean" title="与磁盘内容一致">已保存</span>';
    else if (doc && doc.status === 'loading') stateHtml = '<span class="ft-state is-loading">正在读取…</span>';
    var canSave = ready && dirty && !doc.saving;
    el.innerHTML = '<span class="ft-ico ' + LANG_META[k].fclass + '">' + icon('file') + '</span>' +
      '<span class="ft-path"><span class="ft-name" title="' + esc(path) + '">' + esc(basename(path)) + '</span><span class="ft-dir" title="' + esc(path) + '">' + esc(dirname(path)) + '</span></span>' + stateHtml +
      '<span class="ft-spacer"></span>' +
      (ready ? '<span class="ft-meta">' + lines + ' 行 · ' + formatBytes(doc.bytes) + '</span>' : '') +
      (ready && state.connection === 'api' ? '<button type="button" class="btn btn-sm ft-find" data-action="file-find" data-path="' + esc(path) + '" title="在当前文件中查找 / 替换 (Ctrl+F / Ctrl+H)" aria-label="在当前文件中查找">' + icon('search') + '<span>查找</span></button>' : '') +
      (ready && state.connection === 'api' ? '<button type="button" class="btn btn-sm ft-history" data-action="file-history" data-path="' + esc(path) + '" title="查看历史版本 / 恢复备份（GET /api/file/history）" aria-label="查看历史版本">' + icon('history') + '<span>历史版本</span></button>' : '') +
      (f ? '<button type="button" class="btn btn-sm ft-reveal" data-action="reveal-module" data-path="' + esc(path) + '" title="在 Architecture.atlas 中选中所属模块" aria-label="在画布中定位模块">' + icon('map') + '<span>定位</span></button>' : '') +
      '<button type="button" class="btn btn-primary btn-sm ft-save" data-action="save-file" data-path="' + esc(path) + '" ' + (canSave ? '' : 'disabled') + ' title="保存 (Ctrl+S)" aria-label="保存文件">' +
      (doc && doc.saving ? '<span class="btn-spinner" aria-hidden="true"></span><span>保存中…</span>' : icon('save') + '<span>保存</span>') + '</button>';
  }
  function renderFileBanner(path) {
    var b = $('#file-banner');
    if (!b) return;
    var doc = state.fileDocs.get(path);
    if (doc && doc.saveError) {
      b.hidden = false;
      b.innerHTML = '<div class="fb-inner">' + icon('error-fill') +
        '<span class="fb-msg">保存失败：' + esc(doc.saveError) + '　编辑内容仍保留在编辑器中，尚未写入磁盘。</span>' +
        '<button type="button" class="btn btn-sm" data-action="save-file" data-path="' + esc(path) + '" ' + (doc.saving ? 'disabled' : '') + '>重试保存</button></div>';
    } else {
      b.hidden = true;
      b.innerHTML = '';
    }
  }
  function renderFileView() {
    var wrap = $('#file-body');
    if (!wrap) return;
    var path = state.tab.indexOf('file:') === 0 ? state.tab.slice(5) : '';
    var doc = state.fileDocs.get(path);
    if (findState.open && (!doc || doc.status !== 'ready' || findState.path !== path)) closeFindBar({ focusEditor: false, clearQuery: true });
    stashFileEditorState();
    renderFileToolbar(path);
    renderFileBanner(path);
    if (!doc) {
      state._mountedFile = null;
      wrap.innerHTML = '<div class="file-state"><div class="fs-title">文件标签已失效</div><div class="fs-actions"><button type="button" class="btn btn-sm" data-action="show-architecture">返回 Architecture.atlas</button></div></div>';
      return;
    }
    if (doc.status === 'loading') {
      state._mountedFile = null;
      // keep state.focusFileOnMount: focus the textarea as soon as the content has loaded
      wrap.innerHTML = '<div class="file-state" role="status"><span class="fs-spinner" aria-hidden="true"></span><div class="fs-title">正在读取 ' + esc(basename(path)) + '…</div><div class="fs-desc">GET /api/file</div></div>';
      return;
    }
    if (doc.status === 'error' || doc.status === 'unavailable') {
      state._mountedFile = null;
      state.focusFileOnMount = null;
      var offline = doc.status === 'unavailable';
      wrap.innerHTML = '<div class="file-state" role="alert"><div class="fs-icon">' + icon(offline ? 'info' : 'warning') + '</div>' +
        '<div class="fs-title">' + (offline ? '离线演示：无法打开源文件' : '无法读取文件') + '</div>' +
        '<div class="fs-desc"><span class="fs-path">' + esc(path) + '</span><br>' + esc(doc.error || '未知错误') + '</div>' +
        '<div class="fs-actions">' +
        (offline ? '' : '<button type="button" class="btn btn-primary btn-sm" data-action="retry-load-file" data-path="' + esc(path) + '">' + icon('refresh') + '<span>重试</span></button>') +
        '<button type="button" class="btn btn-sm" data-action="show-architecture">' + icon('map') + '<span>返回画布</span></button>' +
        '<button type="button" class="btn btn-sm" data-action="force-close-file" data-path="' + esc(path) + '">关闭标签</button></div>' +
        (offline ? '<div class="fs-hint">通过 <code>atlas studio</code>（或桌面版）访问时，文件编辑通过 <code>GET/POST /api/file</code> 读写真实源码；离线演示用 <code>studio/demo-state.js</code>，不读写真实文件。</div>' : '') +
        '</div>';
      return;
    }
    // ready: mount the editor; the single textarea only belongs to the active file
    wrap.innerHTML = '<div class="file-editor"><div class="file-gutter" id="file-gutter" aria-hidden="true"><div class="file-gutter-inner" id="file-gutter-inner"></div></div>' +
      '<div class="file-find-hit" id="file-find-hit" aria-hidden="true" hidden></div>' +
      '<textarea id="file-textarea" class="file-textarea" wrap="off" spellcheck="false" autocomplete="off" autocapitalize="off" autocorrect="off" aria-label="编辑 ' + esc(path) + '（Ctrl+S 保存）"></textarea></div>';
    var ta = $('#file-textarea');
    ta.value = doc.content;
    state._mountedFile = { path: path };
    doc._lastLineCount = countFileLines(doc.content);
    bindFileTextarea(ta, path, doc);
    buildFileGutter(ta);
    var maxLen = ta.value.length;
    try { ta.setSelectionRange(clamp(doc.selStart, 0, maxLen), clamp(doc.selEnd, 0, maxLen)); } catch (e) {}
    ta.scrollTop = doc.scrollTop || 0;
    ta.scrollLeft = doc.scrollLeft || 0;
    syncGutterScroll(ta);
    if (state.focusFileOnMount === path) {
      state.focusFileOnMount = null;
      try { ta.focus({ preventScroll: true }); } catch (e) {}
    }
    if (findState.open && findState.path === path) findAfterRenderMount();
  }
  function openFileTab(path, opts) {
    opts = opts || {};
    if (!D || !D.fileByPath.has(path)) return;
    var f = D.fileByPath.get(path);
    stashFileEditorState();
    closePopups(); hideEdgeTip(); leaveEdge(); closeQuickOpen(false);
    state.selected = f.module || state.selected;
    state.focusFinding = null;
    state.activeFile = path;
    state.expanded.add(f.module);
    state.mode = null;
    state.leftActive = opts.leftActive || 'architecture';
    if (!state.fileTabs.some(function (t) { return t.path === path; })) state.fileTabs.push({ path: path });
    ensureTreePathVisible(path); // make sure the active file is visible in the Project tree
    state.tab = 'file:' + path;
    state.focusFileOnMount = path;
    var doc = state.fileDocs.get(path);
    if (!doc) {
      doc = createFileDoc(path);
      state.fileDocs.set(path, doc);
      if (state.connection === 'api') loadFileDoc(doc); else markDocOffline(doc);
    }
    renderAll();
  }
  function closeFileTabNow(path) {
    stashFileEditorState();
    var idx = state.fileTabs.findIndex(function (t) { return t.path === path; });
    if (idx < 0) return;
    var wasActive = state.tab === 'file:' + path;
    state.fileTabs.splice(idx, 1);
    state.fileDocs.delete(path);
    if (wasActive) {
      var next = state.fileTabs[Math.min(idx, state.fileTabs.length - 1)];
      if (next) {
        state.tab = 'file:' + next.path;
        state.activeFile = next.path;
        state.focusFileOnMount = next.path;
        var nf = D.fileByPath.get(next.path);
        if (nf) state.selected = nf.module;
      } else {
        state.tab = 'architecture';
        state.activeFile = null;
      }
      state._mountedFile = null;
    } else if (state.activeFile === path) {
      state.activeFile = null;
    }
    renderAll();
  }
  function requestCloseFile(path) {
    var doc = state.fileDocs.get(path);
    if (!doc || doc.status !== 'ready') { closeFileTabNow(path); return; }
    if (doc.saving) { showToast('文件正在保存，请稍候…', 'info'); return; }
    if (fileDocIsDirty(doc)) {
      pendingClosePath = path;
      var dlg = $('#dlg-unsaved');
      if (dlg) {
        $('#unsaved-name').textContent = basename(path);
        $('#unsaved-path').textContent = path;
        if (!dlg.open) dlg.showModal();
      } else {
        closeFileTabNow(path);
      }
      return;
    }
    closeFileTabNow(path);
  }
  function newFileSaveBody(doc, content, baseHash) {
    var body = { path: doc.path, content: content };
    if (typeof baseHash === 'string' && baseHash) body.baseHash = baseHash;
    return body;
  }
  function shortHash(h) {
    h = typeof h === 'string' ? h : '';
    if (!h) return '—';
    return h.length > 14 ? h.slice(0, 12) + '…' : h;
  }
  function applyFileSaveSuccess(doc, sent, data, opts) {
    opts = opts || {};
    doc.savedContent = sent;
    if (typeof data.hash === 'string' && data.hash) doc.savedHash = data.hash;
    doc.bytes = Number.isFinite(data.bytes) ? data.bytes : doc.bytes;
    doc.saving = false; doc.saveError = ''; doc.error = '';
    doc.lastBackup = data.backup || null;
    if (state.fileDocs.get(doc.path) === doc) {
      refreshFileChrome(doc.path);
      var suffix = '';
      if (data.unchanged === true) suffix += ' · 内容与磁盘一致，未生成新备份';
      else if (data.backup) suffix += ' · 上一版已备份';
      if (opts.overwrote) suffix += ' · 已覆盖磁盘上的外部版本';
      if (fileDocIsDirty(doc)) suffix += '；保存期间的新编辑仍未保存。';
      showToast('已保存 ' + doc.path + '（' + formatBytes(doc.bytes) + '）' + suffix, 'success');
    }
    return true;
  }
  async function saveFileDoc(path) {
    var doc = state.fileDocs.get(path);
    if (!doc || doc.status !== 'ready' || doc.saving) return false;
    if (!fileDocIsDirty(doc)) {
      if (doc.saveError) { doc.saveError = ''; refreshFileChrome(path); }
      showToast('没有需要保存的更改。', 'info');
      return true;
    }
    if (state.connection !== 'api') {
      doc.saveError = '离线演示模式没有 /api/file，无法保存。';
      refreshFileChrome(path);
      showToast('保存失败：' + doc.saveError, 'error');
      return false;
    }
    var sent = doc.content;
    doc.saving = true; doc.saveError = '';
    refreshFileChrome(path);
    var success = false;
    try {
      var res = await fetch('/api/file', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
        body: JSON.stringify(newFileSaveBody(doc, sent, doc.savedHash))
      });
      var data = null;
      try { data = await res.json(); } catch (e) { data = null; }
      if (res.status === 409 && data && typeof data.currentHash === 'string' && typeof data.currentContent === 'string') {
        // Optimistic-concurrency conflict: disk is ahead of our baseHash. Do NOT overwrite here.
        doc.saving = false;
        if (state.fileDocs.get(path) === doc && doc.status === 'ready') {
          refreshFileChrome(path);
          openConflictDialog({
            doc: doc, sent: sent,
            path: (typeof data.path === 'string' && data.path) ? data.path : doc.path,
            currentHash: data.currentHash, currentContent: data.currentContent,
            bytes: data.bytes, error: data.error || ''
          });
        } else if (state.fileDocs.get(path) === doc) {
          doc.saveError = (data && data.error) ? String(data.error) : '保存冲突（HTTP 409）';
          refreshFileChrome(path);
          showToast('保存失败：' + doc.saveError, 'error');
        }
        return false;
      }
      if (!res.ok) throw new Error((data && data.error) ? String(data.error) : ('HTTP ' + res.status + (res.statusText ? ' ' + res.statusText : '')));
      if (!data || data.ok !== true) throw new Error((data && data.error) ? String(data.error) : '保存响应缺少 ok:true');
      applyFileSaveSuccess(doc, sent, data, {});
      success = true;
    } catch (err) {
      doc.saving = false;
      doc.saveError = (err && err.message) ? err.message : String(err);
      success = false;
      if (state.fileDocs.get(path) === doc) {
        refreshFileChrome(path);
        showToast('保存失败：' + doc.saveError + '（编辑内容已保留）', 'error');
      }
    }
    return success;
  }

  // ── task-23: save conflict (409) + version history / restore ─────────────────
  var conflictState = null;
  var historyState = null;
  var historyListSeq = 0;

  function fillConflictDialog() {
    var st = conflictState; if (!st) return;
    var pathEl = $('#conflict-path'); if (pathEl) pathEl.textContent = st.path || (st.doc && st.doc.path) || '';
    var baseEl = $('#conflict-base-hash');
    if (baseEl) {
      var bh = (st.doc && typeof st.doc.savedHash === 'string') ? st.doc.savedHash : '';
      baseEl.textContent = shortHash(bh); baseEl.title = bh || '未知（本次会话没有基准 hash）';
    }
    var curEl = $('#conflict-current-hash');
    if (curEl) { curEl.textContent = shortHash(st.currentHash); curEl.title = st.currentHash || ''; }
  }
  function setConflictError(msg) {
    if (conflictState) conflictState.error = msg || '';
    var e = $('#conflict-error'); if (e) { e.textContent = msg || ''; e.hidden = !msg; }
  }
  function syncConflictControls() {
    var dlg = $('#dlg-conflict'); if (!dlg) return;
    var busy = !!(conflictState && conflictState.busy);
    dlg.classList.toggle('is-running', busy);
    dlg.setAttribute('aria-busy', busy ? 'true' : 'false');
    ['#conflict-cancel', '#conflict-reload', '#conflict-overwrite', '#conflict-close-x'].forEach(function (s) { var el = $(s); if (el) el.disabled = busy; });
    var ob = $('#conflict-overwrite');
    if (ob) ob.innerHTML = busy ? '<span class="btn-spinner" aria-hidden="true"></span><span>正在覆盖保存…</span>' : icon('save') + '<span>用我的内容覆盖</span>';
  }
  function openConflictDialog(c) {
    var dlg = $('#dlg-conflict'); if (!dlg) return;
    conflictState = { doc: c.doc, sent: c.sent, path: c.path || c.doc.path, currentHash: c.currentHash, currentContent: c.currentContent, bytes: c.bytes, busy: false, error: '', resolved: false };
    fillConflictDialog(); setConflictError('');
    syncConflictControls();
    if (!dlg.open) {
      try { dlg.showModal(); } catch (e) { dlg.setAttribute('open', ''); }
      setTimeout(function () { try { var b = $('#conflict-cancel'); if (b && dlg.open && !(conflictState && conflictState.busy) && document.activeElement !== b) b.focus(); } catch (e) {} }, 30);
    }
  }
  function onConflictCancelOrClose() {
    var st = conflictState; if (!st || st.busy) return;
    var wasResolved = !!st.resolved;
    conflictState = null;
    syncConflictControls();
    if (!wasResolved) {
      showToast('已取消保存：本地编辑仍保留（未保存），磁盘未被写入。', 'info');
      try { var ta = $('#file-textarea'); if (ta && state.tab === 'file:' + st.doc.path) ta.focus({ preventScroll: true }); } catch (e) {}
    }
  }
  function applyConflictReload() {
    var st = conflictState; var dlg = $('#dlg-conflict');
    if (!st || st.busy || !st.doc || state.fileDocs.get(st.doc.path) !== st.doc) return;
    var doc = st.doc;
    if (doc.status !== 'ready') { setConflictError('文件当前不是可编辑状态，无法重新载入。'); return; }
    if (state.tab === 'file:' + doc.path) stashFileEditorState();
    doc.content = st.currentContent;
    doc.savedContent = st.currentContent;
    doc.savedHash = st.currentHash;
    doc.bytes = Number.isFinite(st.bytes) ? st.bytes : new Blob([st.currentContent]).size;
    doc.status = 'ready'; doc.error = ''; doc.saveError = ''; doc.saving = false;
    doc.selStart = clamp(doc.selStart, 0, doc.content.length);
    doc.selEnd = clamp(doc.selEnd, 0, doc.content.length);
    doc.rev += 1;
    st.resolved = true;
    if (dlg && dlg.open) dlg.close();
    renderAll();
    try { var ta = $('#file-textarea'); if (ta && state.tab === 'file:' + doc.path) ta.focus({ preventScroll: true }); } catch (e) {}
    showToast('已重新载入磁盘版本：本地未保存的编辑已被替换。', 'success');
  }
  async function resolveConflictOverwrite() {
    var st = conflictState; var dlg = $('#dlg-conflict');
    if (!st || st.busy) return;
    var doc = st.doc;
    if (!doc || state.fileDocs.get(doc.path) !== doc || doc.status !== 'ready') { setConflictError('文件标签已失效或不可编辑，无法覆盖保存。'); return; }
    var local = doc.content; // the user's current editor content (dialog is modal, so this is stable)
    st.busy = true; setConflictError(''); syncConflictControls();
    try {
      var res = await fetch('/api/file', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
        body: JSON.stringify(newFileSaveBody(doc, local, st.currentHash)) // deliberately use the disk hash from the 409
      });
      var data = null; try { data = await res.json(); } catch (e) { data = null; }
      if (conflictState !== st) return;
      if (res.status === 409 && data && typeof data.currentHash === 'string' && typeof data.currentContent === 'string') {
        // disk changed AGAIN: show the new conflict, never auto-retry in a loop
        st.currentHash = data.currentHash; st.currentContent = data.currentContent; st.bytes = data.bytes; st.busy = false;
        fillConflictDialog(); syncConflictControls();
        setConflictError('磁盘文件再次发生了变化（新的冲突）。刚才的覆盖没有写入磁盘：请重新选择「重新载入磁盘版本」或「用我的内容覆盖」；不会自动重试。');
        return;
      }
      if (!res.ok) throw new Error((data && data.error) ? String(data.error) : ('HTTP ' + res.status + (res.statusText ? ' ' + res.statusText : '')));
      if (!data || data.ok !== true) throw new Error((data && data.error) ? String(data.error) : '保存响应缺少 ok:true');
      st.busy = false;
      st.resolved = true;
      applyFileSaveSuccess(doc, local, data, { overwrote: true });
      if (dlg && dlg.open) dlg.close();
      conflictState = null;
      try { var ta = $('#file-textarea'); if (ta && state.tab === 'file:' + doc.path) ta.focus({ preventScroll: true }); } catch (e) {}
    } catch (err) {
      if (conflictState !== st) return;
      st.busy = false; syncConflictControls();
      setConflictError('覆盖保存失败：' + ((err && err.message) ? err.message : String(err)) + '。本地编辑仍保留在编辑器中，未写入磁盘；可重试。');
    }
  }

  function historyBackupTime(name) {
    var m = /^(\d{4})(\d{2})(\d{2})-(\d{2})(\d{2})(\d{2})/.exec(String(name || ''));
    if (!m) return '';
    return m[1] + '-' + m[2] + '-' + m[3] + ' ' + m[4] + ':' + m[5] + ':' + m[6];
  }
  function setHistoryError(msg) {
    if (historyState) historyState.error = msg || '';
    var e = $('#history-error'); if (e) { e.textContent = msg || ''; e.hidden = !msg; }
  }
  function updateHistoryControls() {
    var dlg = $('#dlg-history'); var st = historyState; if (!dlg) return;
    var busy = !!(st && st.busy);
    dlg.classList.toggle('is-running', busy);
    dlg.setAttribute('aria-busy', busy ? 'true' : 'false');
    var canRestore = !!(st && st.selected && !st.loading && !st.loadError && !busy && st.items && st.items.length);
    var rb = $('#history-restore');
    if (rb) { rb.disabled = !canRestore; rb.innerHTML = busy ? '<span class="btn-spinner" aria-hidden="true"></span><span>正在恢复…</span>' : icon('history') + '<span>恢复此版本</span>'; }
    ['#history-cancel', '#history-close-x'].forEach(function (s) { var el = $(s); if (el) el.disabled = busy; });
    $$('#history-list .hist-row').forEach(function (r) { r.disabled = busy; });
    var sel = $('#history-selected');
    if (sel) {
      if (st && st.selected && st.items && st.items.length) {
        sel.hidden = false; sel.innerHTML = '将恢复：<code>' + esc(st.selected) + '</code>（恢复前会先备份当前版本）';
      } else { sel.hidden = true; sel.innerHTML = ''; }
    }
  }
  function historyRowHtml(item) {
    var name = item && item.name ? String(item.name) : '';
    var bytes = Number(item && item.bytes) || 0;
    var file = item && item.file ? String(item.file) : '';
    var t = historyBackupTime(name);
    var on = !!(historyState && historyState.selected === name);
    return '<button type="button" class="hist-row' + (on ? ' is-selected' : '') + '" role="option" aria-selected="' + (on ? 'true' : 'false') + '" data-backup="' + esc(name) + '" title="' + esc(file || name) + '">' +
      '<span class="hist-radio" aria-hidden="true"></span>' +
      '<span class="hist-main"><span class="hist-name">' + esc(name) + '</span><span class="hist-sub">' + (t ? esc(t) + ' · ' : '') + esc(formatBytes(bytes)) + (file ? ' · ' + esc(file) : '') + '</span></span>' +
      '<span class="hist-bytes">' + esc(formatBytes(bytes)) + '</span></button>';
  }
  function renderHistoryList() {
    var st = historyState; var list = $('#history-list'); if (!list) return;
    var scroll = list.scrollTop;
    if (!st) { list.innerHTML = ''; updateHistoryControls(); return; }
    if (st.loading) list.innerHTML = '<div class="hist-empty" role="status"><span class="fs-spinner" aria-hidden="true"></span><span>正在读取历史版本…</span></div>';
    else if (st.loadError) list.innerHTML = '<div class="hist-empty is-error" role="alert"><span>无法读取历史版本：' + esc(st.loadError) + '</span><button type="button" class="btn btn-sm" id="history-retry">重试</button></div>';
    else if (!st.items.length) list.innerHTML = '<div class="hist-empty">还没有历史备份。备份只在保存时生成：每次成功保存会先把被覆盖的旧版本存入 <code>.autoatlas/backups/files/…</code>。</div>';
    else list.innerHTML = st.items.map(historyRowHtml).join('');
    list.scrollTop = scroll;
    updateHistoryControls();
  }
  function selectHistoryItem(name) {
    var st = historyState; if (!st || st.busy || st.loading || st.loadError) return;
    if (!st.items.some(function (it) { return it.name === name; })) return;
    st.selected = name;
    $$('#history-list .hist-row').forEach(function (r) { var on = r.dataset.backup === name; r.classList.toggle('is-selected', on); r.setAttribute('aria-selected', on ? 'true' : 'false'); });
    updateHistoryControls();
  }
  async function loadHistory(path) {
    var st = historyState; if (!st || st.path !== path) return;
    var seq = ++historyListSeq;
    st.loading = true; st.loadError = ''; st.items = []; st.selected = null; st.error = '';
    var he = $('#history-error'); if (he) { he.hidden = true; he.textContent = ''; }
    renderHistoryList();
    try {
      var res = await fetch('/api/file/history?path=' + encodeURIComponent(path), { headers: { Accept: 'application/json' }, cache: 'no-store' });
      var data = null; try { data = await res.json(); } catch (e) { data = null; }
      if (seq !== historyListSeq || historyState !== st) return;
      if (!res.ok) throw new Error((data && data.error) ? String(data.error) : ('HTTP ' + res.status + (res.statusText ? ' ' + res.statusText : '')));
      if (!data || !Array.isArray(data.backups)) throw new Error('响应格式不符合约定：缺少 backups 数组');
      st.items = data.backups.filter(function (it) { return it && typeof it.name === 'string' && it.name; }).map(function (it) { return { name: String(it.name), bytes: Number(it.bytes) || 0, file: it.file ? String(it.file) : '' }; });
      st.loading = false; st.loaded = true;
      renderHistoryList();
    } catch (err) {
      if (seq !== historyListSeq || historyState !== st) return;
      st.loading = false; st.loadError = (err && err.message) ? err.message : String(err);
      renderHistoryList();
    }
  }
  function openHistoryDialog(path) {
    var doc = state.fileDocs.get(path);
    var dlg = $('#dlg-history'); if (!dlg) return;
    if (!doc || doc.status !== 'ready') { showToast('文件尚未就绪，无法查看历史版本。', 'info'); return; }
    if (state.connection !== 'api') { showToast('历史版本需要本地引擎（atlas studio）。', 'warn'); return; }
    closePopups(); hideEdgeTip(); leaveEdge(); closeQuickOpen(false);
    historyListSeq += 1;
    historyState = { path: path, doc: doc, items: [], selected: null, loading: true, loaded: false, loadError: '', error: '', busy: false, resolved: false };
    var ttl = $('#dlg-history-title'); if (ttl) ttl.textContent = '历史版本 — ' + basename(path);
    var hp = $('#history-path'); if (hp) hp.textContent = path;
    var he = $('#history-error'); if (he) { he.hidden = true; he.textContent = ''; }
    var hl = $('#history-list'); if (hl) hl.scrollTop = 0;
    var sel = $('#history-selected'); if (sel) sel.hidden = true;
    renderHistoryList();
    if (!dlg.open) { try { dlg.showModal(); } catch (e) { dlg.setAttribute('open', ''); } }
    loadHistory(path);
  }
  async function restoreHistorySelection() {
    var st = historyState; if (!st || st.busy || !st.selected || st.loading || st.loadError) return;
    var doc = st.doc; if (!doc || state.fileDocs.get(doc.path) !== doc || doc.status !== 'ready') { setHistoryError('文件标签已失效或不可编辑，无法恢复历史版本。'); return; }
    var name = st.selected;
    if (fileDocIsDirty(doc)) {
      var ok = false;
      try { ok = window.confirm('“' + basename(doc.path) + '” 有未保存的本地编辑。恢复历史版本会丢弃这些未保存的修改（当前磁盘版本会先备份）。继续恢复吗？'); } catch (e) { ok = false; }
      if (!ok) return;
    }
    var seq = historyListSeq;
    st.busy = true; st.error = ''; setHistoryError(''); updateHistoryControls();
    try {
      var res = await fetch('/api/file/restore', { method: 'POST', headers: { 'Content-Type': 'application/json', Accept: 'application/json' }, body: JSON.stringify({ path: doc.path, backup: name }) });
      var data = null; try { data = await res.json(); } catch (e) { data = null; }
      if (historyState !== st || seq !== historyListSeq) return;
      if (!res.ok) throw new Error((data && data.error) ? String(data.error) : ('HTTP ' + res.status + (res.statusText ? ' ' + res.statusText : '')));
      if (!data || data.ok !== true) throw new Error((data && data.error) ? String(data.error) : '恢复响应缺少 ok:true');
      var gres = await fetch('/api/file?path=' + encodeURIComponent(doc.path), { headers: { Accept: 'application/json' }, cache: 'no-store' });
      var gdata = null; try { gdata = await gres.json(); } catch (e) { gdata = null; }
      if (historyState !== st || seq !== historyListSeq) return;
      if (!gres.ok) throw new Error('恢复已写入，但重新读取失败：' + ((gdata && gdata.error) ? String(gdata.error) : ('HTTP ' + gres.status)));
      if (!gdata || typeof gdata.content !== 'string' || typeof gdata.hash !== 'string') throw new Error('恢复后重新读取的响应缺少 content/hash');
      if (state.tab === 'file:' + doc.path) stashFileEditorState();
      doc.content = gdata.content;
      doc.savedContent = gdata.content;
      doc.savedHash = gdata.hash;
      doc.bytes = Number.isFinite(gdata.bytes) ? gdata.bytes : new Blob([gdata.content]).size;
      doc.status = 'ready'; doc.error = ''; doc.saveError = ''; doc.saving = false;
      doc.selStart = clamp(doc.selStart, 0, doc.content.length);
      doc.selEnd = clamp(doc.selEnd, 0, doc.content.length);
      doc.rev += 1;
      st.busy = false; st.resolved = true;
      var dlg = $('#dlg-history'); if (dlg && dlg.open) dlg.close();
      historyState = null;
      renderAll();
      try { var ta = $('#file-textarea'); if (ta && state.tab === 'file:' + doc.path) ta.focus({ preventScroll: true }); } catch (e) {}
      showToast('已恢复历史版本 ' + name + '（' + formatBytes(doc.bytes) + '）；当前版本已先备份。', 'success');
      return;
    } catch (err) {
      if (historyState !== st || seq !== historyListSeq) return;
      st.busy = false; updateHistoryControls();
      setHistoryError('恢复失败：' + ((err && err.message) ? err.message : String(err)) + '。编辑器内容仍保留，未写入磁盘。');
    }
  }
  function bindFileReliabilityUi() {
    var cdlg = $('#dlg-conflict');
    if (cdlg) {
      cdlg.addEventListener('cancel', function (e) {
        if (conflictState && conflictState.busy) { e.preventDefault(); e.stopPropagation(); showToast('正在覆盖保存，请稍候…', 'info'); }
      });
      cdlg.addEventListener('close', function () { if (conflictState) onConflictCancelOrClose(); else syncConflictControls(); });
      var rbtn = $('#conflict-reload'); if (rbtn) rbtn.addEventListener('click', applyConflictReload);
      var obtn = $('#conflict-overwrite'); if (obtn) obtn.addEventListener('click', resolveConflictOverwrite);
    }
    var hdlg = $('#dlg-history');
    if (hdlg) {
      hdlg.addEventListener('cancel', function (e) {
        if (historyState && historyState.busy) { e.preventDefault(); e.stopPropagation(); showToast('正在恢复历史版本，请稍候…', 'info'); }
      });
      hdlg.addEventListener('close', function () { if (historyState) { historyState = null; historyListSeq += 1; } });
      var restoreBtn = $('#history-restore'); if (restoreBtn) restoreBtn.addEventListener('click', restoreHistorySelection);
      var list = $('#history-list');
      if (list) {
        list.addEventListener('click', function (e) {
          var target = e.target;
          var retry = target && target.closest ? target.closest('#history-retry') : null;
          if (retry) { loadHistory(historyState && historyState.path); return; }
          var row = target && target.closest ? target.closest('.hist-row') : null;
          if (row && historyState && !historyState.busy) selectHistoryItem(row.dataset.backup);
        });
        list.addEventListener('keydown', function (e) {
          if (!historyState || historyState.busy || historyState.loading || historyState.loadError) return;
          if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp' && e.key !== 'Home' && e.key !== 'End') return;
          var rows = $$('#history-list .hist-row'); if (!rows.length) return;
          var idx = rows.indexOf(document.activeElement);
          if (idx < 0) idx = rows.findIndex(function (r) { return r.dataset.backup === historyState.selected; });
          if (e.key === 'ArrowDown') idx = Math.min(rows.length - 1, idx + 1);
          else if (e.key === 'ArrowUp') idx = Math.max(0, idx - 1);
          else if (e.key === 'Home') idx = 0;
          else idx = rows.length - 1;
          e.preventDefault();
          var row = rows[idx]; if (row) { selectHistoryItem(row.dataset.backup); row.focus(); }
        });
      }
    }
  }
  // ── task-27: in-file find / replace (literal, textarea native selection) ────
  var findState = { open: false, path: '', query: '', replacement: '', caseSensitive: false, matches: [], index: -1, msg: '', selectedRange: null };

  function findActiveDoc() {
    if (state.tab.indexOf('file:') !== 0) return null;
    var d = state.fileDocs.get(state.tab.slice(5));
    return (d && d.status === 'ready') ? d : null;
  }
  function findBarEl() { return $('#file-find'); }
  function computeFindMatches(content, query, caseSensitive) {
    var out = [];
    if (!query) return out;
    var src = String(content == null ? '' : content);
    var q = String(query);
    var hay = caseSensitive ? src : src.toLowerCase();
    var needle = caseSensitive ? q : q.toLowerCase();
    if (!needle) return out;
    var from = 0;
    while (from <= hay.length) {
      var at = hay.indexOf(needle, from);
      if (at < 0) break;
      out.push({ start: at, end: at + needle.length });
      from = at + needle.length;
    }
    return out;
  }
  function findScrollTo(ta, start) {
    try {
      var lh = parseFloat(getComputedStyle(ta).lineHeight);
      if (!isFinite(lh) || lh <= 0) lh = 18;
      var s = ta.value; var line = 0; var lim = Math.min(start, s.length);
      for (var i = 0; i < lim; i += 1) if (s.charCodeAt(i) === 10) line += 1;
      var top = line * lh;
      var viewTop = ta.scrollTop; var viewH = ta.clientHeight || 300;
      if (top < viewTop + lh || top > viewTop + viewH - lh * 2) {
        ta.scrollTop = Math.max(0, Math.round(top - viewH / 2 + lh));
      }
      syncGutterScroll(ta);
    } catch (e) {}
  }
  // Select a match with textarea.setSelectionRange (no input event -> no dirty change). The textarea is
  // focused so the native selection is visible; if focus was in a find-bar input/button we restore that
  // focus and its caret exactly, so continued typing / Enter / Shift+Enter keep working.
  function findSelectRange(match, opts) {
    opts = opts || {};
    var ta = $('#file-textarea'); if (!ta || !match) return;
    var bar = findBarEl(); var ae = document.activeElement;
    var inBar = !!(bar && ae && ae !== ta && bar.contains(ae) && (ae.tagName === 'INPUT' || ae.tagName === 'BUTTON'));
    var keepSel = null;
    if (inBar && ae.tagName === 'INPUT' && typeof ae.selectionStart === 'number') keepSel = { s: ae.selectionStart, e: ae.selectionEnd };
    try { ta.focus({ preventScroll: true }); } catch (e) {}
    try { ta.setSelectionRange(match.start, match.end); } catch (e) {}
    if (inBar && ae && document.activeElement !== ae) {
      try { ae.focus({ preventScroll: true }); if (keepSel) ae.setSelectionRange(keepSel.s, keepSel.e); } catch (e) {}
    }
    findState.selectedRange = { start: match.start, end: match.end };
    if (opts.scroll !== false) findScrollTo(ta, match.start);
    var doc = findActiveDoc();
    if (doc) { doc.selStart = match.start; doc.selEnd = match.end; doc.scrollTop = ta.scrollTop; doc.scrollLeft = ta.scrollLeft; }
  }
  var findMeasureCtx = null;
  function findCharWidth(cs, fs) {
    try {
      if (!findMeasureCtx) findMeasureCtx = document.createElement('canvas').getContext('2d');
      findMeasureCtx.font = (cs.fontWeight || '400') + ' ' + fs + 'px ' + cs.fontFamily;
      return findMeasureCtx.measureText('0123456789').width / 10;
    } catch (e) { return fs * 0.6; }
  }
  // Current-match highlight: Chromium does not paint a textarea's native selection while the find input
  // is focused, so draw one positioned block BEHIND the transparent-background textarea for the active
  // match only (not an all-matches overlay). Textarea selection is still set via setSelectionRange.
  function findUpdateHit() {
    var hit = $('#file-find-hit'); var ta = $('#file-textarea'); var ed = hit && hit.parentElement;
    if (!hit || !ta) return;
    var fb = $('#file-find');
    var show = findState.open && findState.matches.length > 0 && findState.index >= 0 && findState.index < findState.matches.length && !!(fb && !fb.hidden);
    if (!show) { hit.hidden = true; if (ed) ed.classList.remove('is-find-open'); return; }
    var m = findState.matches[findState.index];
    var cs = getComputedStyle(ta);
    var lh = parseFloat(cs.lineHeight) || 20;
    var fs = parseFloat(cs.fontSize) || 12.5;
    var pl = parseFloat(cs.paddingLeft) || 0, pt = parseFloat(cs.paddingTop) || 0;
    var cw = findCharWidth(cs, fs);
    var content = ta.value;
    var line = 0; for (var i = 0; i < m.start && i < content.length; i += 1) if (content.charCodeAt(i) === 10) line += 1;
    var lineStart = content.lastIndexOf('\n', m.start - 1) + 1;
    var col = 0, j;
    for (j = lineStart; j < m.start; j += 1) col += (content.charCodeAt(j) === 9 ? 2 : 1);
    var cells = 0;
    for (j = m.start; j < m.end; j += 1) cells += (content.charCodeAt(j) === 9 ? 2 : 1);
    var left = ta.offsetLeft + pl + col * cw - ta.scrollLeft;
    var top = ta.offsetTop + pt + line * lh - ta.scrollTop;
    if (top + lh < pt || top > ta.clientHeight || left + cells * cw < 0 || left > ta.clientWidth) { hit.hidden = true; if (ed) ed.classList.remove('is-find-open'); return; }
    hit.hidden = false;
    hit.style.left = Math.round(left) + 'px';
    hit.style.top = Math.round(top) + 'px';
    hit.style.width = Math.max(2, Math.round(cells * cw)) + 'px';
    hit.style.height = Math.round(lh) + 'px';
    if (ed) ed.classList.add('is-find-open');
  }
  function updateFindUI() {
    var bar = findBarEl(); if (!bar) return;
    var countEl = $('#find-count'), msgEl = $('#find-msg'), msgRow = $('#find-msg-row');
    var prev = $('#find-prev'), next = $('#find-next'), caseBtn = $('#find-case'), one = $('#find-replace-one'), all = $('#find-replace-all');
    var n = findState.matches.length; var has = !!findState.query && n > 0;
    var countText = has ? ((findState.index >= 0 ? findState.index + 1 : 0) + ' / ' + n) : '0 / 0';
    if (countEl) {
      countEl.textContent = countText;
      countEl.classList.toggle('is-nomatch', !!findState.query && !n);
      countEl.title = has ? ('第 ' + (findState.index + 1) + ' 个匹配，共 ' + n + ' 个' + (findState.caseSensitive ? '（区分大小写）' : '（不区分大小写）')) : '没有匹配';
    }
    if (prev) prev.disabled = !has;
    if (next) next.disabled = !has;
    if (one) one.disabled = !has;
    if (all) all.disabled = !has;
    if (caseBtn) {
      caseBtn.setAttribute('aria-pressed', findState.caseSensitive ? 'true' : 'false');
      caseBtn.title = findState.caseSensitive ? '区分大小写：开（点击切换）' : '区分大小写：关（点击切换）';
    }
    var text = findState.msg || '';
    if (!text && findState.query && !n) text = '未找到 “' + findState.query + '”' + (findState.caseSensitive ? '（区分大小写）' : '（不区分大小写）');
    var cls = '';
    if (text) cls = /^已替换/.test(text) ? 'is-ok' : (/^未找到/.test(text) ? 'is-nomatch' : '');
    if (msgEl) { msgEl.textContent = text; msgEl.className = 'ff-msg' + (cls ? ' ' + cls : ''); }
    if (msgRow) msgRow.hidden = !text;
    bar.classList.toggle('is-nomatch', !!findState.query && !n);
    findUpdateHit();
  }
  function findClearOwnedSelection() {
    var ta = $('#file-textarea'); var r = findState.selectedRange;
    if (ta && r && ta.selectionStart === r.start && ta.selectionEnd === r.end) {
      try { ta.setSelectionRange(r.start, r.start); } catch (e) {}
    }
    findState.selectedRange = null;
  }
  function findRecompute() {
    var doc = findActiveDoc(); var ta = $('#file-textarea');
    if (!doc || !ta || !findState.open) { findState.matches = []; findState.index = -1; updateFindUI(); return; }
    var oldRange = findState.selectedRange;
    findState.matches = computeFindMatches(doc.content, findState.query, findState.caseSensitive);
    var n = findState.matches.length;
    if (!n) {
      findState.index = -1;
      if (oldRange && ta.selectionStart === oldRange.start && ta.selectionEnd === oldRange.end) {
        try { ta.setSelectionRange(oldRange.start, oldRange.start); } catch (e) {}
      }
      findState.selectedRange = null;
      updateFindUI();
      return;
    }
    findState.index = 0;
    findSelectRange(findState.matches[0]);
    updateFindUI();
  }
  function findStep(dir) {
    var n = findState.matches.length; if (!n) { updateFindUI(); return; }
    findState.msg = '';
    if (findState.index < 0) findState.index = dir > 0 ? 0 : n - 1;
    else findState.index = (findState.index + dir + n) % n;
    findSelectRange(findState.matches[findState.index]);
    updateFindUI();
  }
  function findSetCaret(pos) {
    var ta = $('#file-textarea'); if (!ta) return;
    pos = clamp(pos, 0, ta.value.length);
    try { ta.setSelectionRange(pos, pos); } catch (e) {}
    findState.selectedRange = null;
    findScrollTo(ta, pos);
  }
  function findCommitContent(newContent) {
    var doc = findActiveDoc(); var ta = $('#file-textarea');
    if (!doc || !ta) return false;
    doc.content = newContent;
    ta.value = newContent;
    doc._lastLineCount = countFileLines(newContent);
    buildFileGutter(ta);
    refreshFileChrome(doc.path);
    return true;
  }
  function findReplaceCurrent() {
    var doc = findActiveDoc(); var ta = $('#file-textarea');
    if (!doc || !ta || !findState.query || !findState.matches.length) return false;
    var qi = -1;
    for (var i = 0; i < findState.matches.length; i += 1) {
      if (findState.matches[i].start === ta.selectionStart && findState.matches[i].end === ta.selectionEnd) { qi = i; break; }
    }
    var m;
    if (qi >= 0) { m = findState.matches[qi]; findState.index = qi; }
    else {
      // current selection is not a match → pick the next match from the selection end (wrap around)
      var from = ta.selectionEnd; var idx = -1;
      for (var j = 0; j < findState.matches.length; j += 1) { if (findState.matches[j].start >= from) { idx = j; break; } }
      if (idx < 0) idx = 0;
      findState.index = idx; m = findState.matches[idx];
      findSelectRange(m);
    }
    var rep = findState.replacement;
    var afterPos = m.start + rep.length;
    var newContent = doc.content.slice(0, m.start) + rep + doc.content.slice(m.end);
    findCommitContent(newContent);
    findState.matches = computeFindMatches(newContent, findState.query, findState.caseSensitive);
    var n = findState.matches.length;
    findState.selectedRange = null;
    if (n) {
      var ni = -1;
      for (var k = 0; k < n; k += 1) { if (findState.matches[k].start >= afterPos) { ni = k; break; } }
      if (ni < 0) ni = 0;
      findState.index = ni;
      findSelectRange(findState.matches[ni]);
      findState.msg = '已替换 1 处';
    } else {
      findState.index = -1;
      findSetCaret(afterPos);
      findState.msg = '已替换 1 处；没有更多匹配';
    }
    updateFindUI();
    return true;
  }
  function findReplaceAll() {
    var doc = findActiveDoc(); var ta = $('#file-textarea');
    if (!doc || !ta || !findState.query || !findState.matches.length) return 0;
    var matches = findState.matches; var rep = findState.replacement; var content = doc.content;
    var out = []; var last = 0;
    for (var i = 0; i < matches.length; i += 1) {
      out.push(content.slice(last, matches[i].start));
      out.push(rep);
      last = matches[i].end;
    }
    out.push(content.slice(last));
    var newContent = out.join('');
    var count = matches.length;
    var oldSel = ta.selectionStart;
    var oldScrollTop = ta.scrollTop, oldScrollLeft = ta.scrollLeft;
    findCommitContent(newContent);
    findState.matches = computeFindMatches(newContent, findState.query, findState.caseSensitive);
    var n = findState.matches.length;
    if (n) {
      findState.index = 0;
      findSelectRange(findState.matches[0]);
      findState.msg = '已替换 ' + count + ' 处；仍有 ' + n + ' 处匹配';
    } else {
      findState.index = -1;
      var pos = clamp(oldSel, 0, newContent.length);
      try { ta.setSelectionRange(pos, pos); } catch (e) {}
      findState.selectedRange = null;
      ta.scrollTop = oldScrollTop; ta.scrollLeft = oldScrollLeft; syncGutterScroll(ta);
      findState.msg = '已替换 ' + count + ' 处；没有更多匹配';
    }
    updateFindUI();
    return count;
  }
  function openFindBar(mode) {
    var doc = findActiveDoc(), ta = $('#file-textarea'), bar = findBarEl();
    if (!bar || !doc || !ta) return false;
    var wasOpen = findState.open && findState.path === doc.path;
    if (!wasOpen) {
      if (findState.path !== doc.path) { findState.query = ''; findState.replacement = ''; findState.caseSensitive = false; }
      findState.open = true; findState.path = doc.path; findState.matches = []; findState.index = -1; findState.msg = ''; findState.selectedRange = null;
      var fi = $('#find-input'), ri = $('#find-replace');
      if (fi) fi.value = findState.query;
      if (ri) ri.value = findState.replacement;
      bar.hidden = false;
      findRecompute();
    }
    var target = mode === 'replace' ? $('#find-replace') : $('#find-input');
    if (target) { try { target.focus({ preventScroll: true }); target.select(); } catch (e) {} }
    return true;
  }
  function closeFindBar(opts) {
    opts = opts || {};
    var bar = findBarEl();
    findState.open = false; findState.matches = []; findState.index = -1; findState.msg = ''; findState.selectedRange = null;
    if (bar) { bar.hidden = true; bar.classList.remove('is-nomatch'); }
    var msgEl = $('#find-msg'); if (msgEl) { msgEl.textContent = ''; msgEl.className = 'ff-msg'; }
    var msgRow = $('#find-msg-row'); if (msgRow) msgRow.hidden = true;
    findUpdateHit();
    if (opts.clearQuery) {
      findState.query = ''; findState.replacement = ''; findState.caseSensitive = false; findState.path = '';
      var fi = $('#find-input'); if (fi) fi.value = '';
      var ri = $('#find-replace'); if (ri) ri.value = '';
    }
    if (opts.focusEditor !== false) {
      var ta = $('#file-textarea');
      if (ta && state.tab.indexOf('file:') === 0 && findActiveDoc()) { try { ta.focus({ preventScroll: true }); } catch (e) {} }
    }
  }
  function findAfterRenderMount() {
    var doc = findActiveDoc(); var ta = $('#file-textarea');
    if (!doc || !ta || !findState.open || findState.path !== doc.path) return;
    findState.selectedRange = null;
    findState.matches = computeFindMatches(doc.content, findState.query, findState.caseSensitive);
    var n = findState.matches.length;
    if (n) {
      findState.index = Math.min(Math.max(findState.index, 0), n - 1);
      var m = findState.matches[findState.index];
      try { ta.setSelectionRange(m.start, m.end); } catch (e) {}
      findState.selectedRange = { start: m.start, end: m.end };
      findScrollTo(ta, m.start);
    } else { findState.index = -1; }
    updateFindUI();
  }
  function findRefreshAfterTextareaInput() {
    if (!findState.open) return;
    var doc = findActiveDoc(); if (!doc || findState.path !== doc.path) return;
    findState.matches = computeFindMatches(doc.content, findState.query, findState.caseSensitive);
    if (!findState.matches.length) findState.index = -1;
    else if (findState.index >= findState.matches.length) findState.index = findState.matches.length - 1;
    findState.selectedRange = null;
    findState.msg = '';
    updateFindUI();
  }
  function bindFindUi() {
    var bar = findBarEl(); if (!bar) return;
    var fi = $('#find-input'), ri = $('#find-replace');
    if (fi) fi.addEventListener('input', function () { findState.query = fi.value; findState.msg = ''; findRecompute(); });
    if (ri) ri.addEventListener('input', function () { findState.replacement = ri.value; });
    bar.addEventListener('keydown', function (e) {
      if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); closeFindBar({ focusEditor: true }); return; }
      if (e.key === 'Enter' && !e.altKey && !e.ctrlKey && !e.metaKey) {
        var id = document.activeElement && document.activeElement.id;
        if (id === 'find-input') { e.preventDefault(); e.stopPropagation(); findStep(e.shiftKey ? -1 : 1); return; }
        if (id === 'find-replace') {
          e.preventDefault(); e.stopPropagation();
          if (e.shiftKey) findStep(-1); else findReplaceCurrent();
        }
      }
    });
    var prev = $('#find-prev'); if (prev) prev.addEventListener('click', function () { findState.msg = ''; findStep(-1); });
    var next = $('#find-next'); if (next) next.addEventListener('click', function () { findState.msg = ''; findStep(1); });
    var caseBtn = $('#find-case'); if (caseBtn) caseBtn.addEventListener('click', function () { findState.caseSensitive = !findState.caseSensitive; findState.msg = ''; findRecompute(); });
    var one = $('#find-replace-one'); if (one) one.addEventListener('click', function () { findReplaceCurrent(); });
    var all = $('#find-replace-all'); if (all) all.addEventListener('click', function () { findReplaceAll(); });
    var closeBtn = $('#find-close'); if (closeBtn) closeBtn.addEventListener('click', function () { closeFindBar({ focusEditor: true }); });
  }
  // ── task-33: evidence chain (GET /api/evidence; read-only projection, never fabricated) ──
  var EV_FIELD_ORDER = ['kind', 'status', 'summary', 'ruleId', 'severity', 'message', 'evidence', 'fingerprint', 'line', 'dimension', 'sourcePath', 'provenance', 'recorded', 'timestamp', 'commandId', 'command', 'exitCode', 'durationMs', 'required', 'verdict', 'blockingCount', 'advisoryCount', 'blocking', 'advisory', 'agentExitCode', 'promptFile', 'logFile', 'timedOut', 'attempt', 'hash'];

  function getEvidenceIndex() {
    var ev = state.evidence;
    if (!ev || !Array.isArray(ev.nodes)) return null;
    if (state._evIndexFor === ev && state._evIndex) return state._evIndex;
    var byId = new Map(), byEvId = new Map(), modulesById = new Map(), modulesByPath = new Map(), modulesByLabel = new Map();
    ev.nodes.forEach(function (n) {
      if (!n || typeof n.id !== 'string') return;
      byId.set(n.id, n);
      if (n.kind === 'module') {
        modulesById.set(n.id, n);
        if (n.path) modulesByPath.set(n.path, n);
        if (n.label) modulesByLabel.set(n.label, n);
      }
    });
    (Array.isArray(ev.evidence) ? ev.evidence : []).forEach(function (e) { if (e && typeof e.id === 'string') byEvId.set(e.id, e); });
    var idx = { byId: byId, byEvId: byEvId, modulesById: modulesById, modulesByPath: modulesByPath, modulesByLabel: modulesByLabel };
    state._evIndex = idx; state._evIndexFor = ev;
    return idx;
  }
  function matchEvidenceModule(m) {
    var idx = getEvidenceIndex();
    if (!idx || !m) return { node: null, findings: [] };
    var n = idx.modulesById.get(m.id || ('mod:' + m.path)) || idx.modulesByPath.get(m.path) || idx.modulesByLabel.get(m.path) || null;
    if (!n) return { node: null, findings: [] };
    var findings = (Array.isArray(n.childIds) ? n.childIds : []).map(function (id) { return idx.byId.get(id); }).filter(function (x) { return x && x.kind === 'finding'; });
    return { node: n, findings: findings };
  }
  function evStatusIcon(status) {
    if (status === 'blocked') return 'error-fill';
    if (status === 'advisory') return 'warning-fill';
    if (status === 'pass') return 'check';
    return 'info';
  }
  function evStatusClass(status) { var s = String(status || 'unknown'); return /^(blocked|advisory|pass|unknown|not_run|unmatched)$/.test(s) ? s : 'unknown'; }
  function evCounts(findings) {
    var blocked = 0, advisory = 0;
    findings.forEach(function (f) { if (f.status === 'blocked') blocked += 1; else if (f.status === 'advisory') advisory += 1; });
    return { blocked: blocked, advisory: advisory, total: findings.length };
  }
  function evidenceBadgeInfo(m) {
    if (state.connection !== 'api' || !state.evidence) return null;
    var idx = getEvidenceIndex(); if (!idx) return null;
    var mt = matchEvidenceModule(m);
    if (!mt.node) {
      return { present: true, unmatched: true, status: 'unmatched', count: 0, aria: '审计证据未匹配：证据链中没有此模块的节点',
        html: '<span class="mc-ev-badge is-unmatched" data-ev-status="unmatched" role="img" aria-label="审计证据未匹配：证据链中没有此模块的节点" title="证据链未匹配：没有与 id / path / label 对应的 module 节点（不贴状态）">' + icon('warning') + '<span class="mc-ev-text">未匹配</span></span>' };
    }
    var node = mt.node; var c = evCounts(mt.findings); var st = String(node.status || 'unknown'); var cls = evStatusClass(st);
    var aria = '审计证据：' + st + '，' + c.total + ' 个 finding（' + c.blocked + ' blocked，' + c.advisory + ' advisory）';
    var title = '证据审计（/api/evidence）：' + st + ' · ' + c.total + ' 个 finding（' + c.blocked + ' blocked，' + c.advisory + ' advisory）。' + (st === 'pass' ? '静态投影无 finding ≠ 行为已被测试。' : '');
    var countTxt = c.total > 0 ? '<span class="mc-ev-count">' + c.total + '</span>' : '';
    var html = '<span class="mc-ev-badge is-' + cls + '" data-ev-status="' + esc(st) + '" role="img" aria-label="' + esc(aria) + '" title="' + esc(title) + '">' + icon(evStatusIcon(st)) + '<span class="mc-ev-text">' + esc(st) + '</span>' + countTxt + '</span>';
    return { present: true, unmatched: false, status: st, count: c.total, aria: aria, html: html };
  }
  function evJson(value) {
    try { return JSON.stringify(value, null, 2); } catch (e) { return String(value); }
  }
  function evidenceSnapshotHtml(node, skipMissingBeforeAfter) {
    if (!node) return '<div class="ev-notrecorded" data-ev-notrecorded="before-after-review">before / after / review：未匹配到节点 — 未记录（not recorded）</div>';
    var html = '';
    var hasBefore = node.before !== undefined && node.before !== null;
    var hasAfter = node.after !== undefined && node.after !== null;
    if (!hasBefore && !hasAfter) {
      if (!skipMissingBeforeAfter) html += '<div class="ev-notrecorded" data-ev-notrecorded="before-after">before / after：未记录（not recorded）· 暂无可对比快照</div>';
    } else {
      html += '<div class="ev-snap"><div class="ev-snap-label">node.before / node.after（节点记录）</div><pre class="ev-json">' + esc(evJson({ before: hasBefore ? node.before : null, after: hasAfter ? node.after : null })) + '</pre></div>';
    }
    if (node.review !== undefined && node.review !== null) html += '<div class="ev-snap"><div class="ev-snap-label">review（人工审阅记录）</div><pre class="ev-json">' + esc(evJson(node.review)) + '</pre></div>';
    else html += '<div class="ev-notrecorded" data-ev-notrecorded="review">review：未记录（not recorded）</div>';
    return html;
  }
  // ── task-35: real before/after comparisons (B3 attempt_before_after + legacy attempt_sequence) ──
  function evSideHas(side, k) { return !!side && typeof side === 'object' && Object.prototype.hasOwnProperty.call(side, k) && side[k] !== undefined && side[k] !== null; }
  function evCompValueHtml(v) {
    if (v === null) return '<span class="ev-null-val">null（未记录）</span>';
    if (v === undefined) return '<span class="ev-null-val">未记录（not recorded）</span>';
    if (typeof v === 'boolean' || typeof v === 'number' || typeof v === 'string') return '<code>' + esc(String(v)) + '</code>';
    return '<code>' + esc(evJson(v)) + '</code>';
  }
  function evVerdictClass(v) {
    var s = String(v || '').toUpperCase();
    if (s === 'BLOCKED') return 'is-blocked';
    if (s === 'PASS_WITH_ADVISORY') return 'is-advisory';
    if (s === 'PASS') return 'is-pass';
    return 'is-unknown';
  }
  function evCompFindingsList(findings) {
    if (!Array.isArray(findings)) return '';
    if (!findings.length) return '<div class="ev-comp-empty">无 findings（[]）</div>';
    return '<div class="ev-comp-findings-list">' + findings.map(function (f) {
      if (!f || typeof f !== 'object' || Array.isArray(f)) return '<div class="ev-comp-finding"><code>' + esc(String(f)) + '</code></div>';
      var bits = [];
      if (evSideHas(f, 'ruleId')) bits.push('<span class="ev-cf-rule">' + esc(String(f.ruleId)) + '</span>');
      if (evSideHas(f, 'severity')) bits.push('<span class="ev-cf-sev">' + esc(String(f.severity)) + '</span>');
      if (evSideHas(f, 'blocking')) bits.push('<span class="ev-cf-blocking">blocking <code>' + esc(String(f.blocking)) + '</code></span>');
      var sub = [];
      if (evSideHas(f, 'fingerprint')) sub.push('<code class="ev-cf-fp">' + esc(String(f.fingerprint)) + '</code>');
      if (evSideHas(f, 'file')) sub.push('<span class="ev-cf-file">' + esc(String(f.file)) + '</span>');
      var known = { ruleId: 1, severity: 1, blocking: 1, fingerprint: 1, file: 1 };
      Object.keys(f).sort().forEach(function (k) { if (known[k]) return; var v = f[k]; if (v === undefined) return; sub.push('<span class="ev-cf-extra">' + esc(k) + '=' + esc(typeof v === 'object' ? evJson(v) : String(v)) + '</span>'); });
      return '<div class="ev-comp-finding">' + (bits.length ? '<div class="ev-cf-top">' + bits.join('') + '</div>' : '') + (sub.length ? '<div class="ev-cf-sub">' + sub.join(' ') + '</div>' : '') + '</div>';
    }).join('') + '</div>';
  }
  function evCompSideHtml(side, role, kind) {
    if (!side || typeof side !== 'object' || Array.isArray(side)) {
      return '<div class="ev-comp-side is-' + role + '" data-comp-side="' + role + '"><div class="ev-comp-side-head"><span class="ev-side-tag">' + role + '</span></div><div class="ev-notrecorded" data-ev-notrecorded="' + role + '">' + role + ' 侧：未记录（not recorded）</div></div>';
    }
    var snapshot = kind === 'attempt_before_after';
    var rows = '';
    var findingsBlock = '';
    function row(label, field, valueHtml) { return '<dt>' + esc(label) + '</dt><dd data-comp-field="' + esc(field) + '">' + valueHtml + '</dd>'; }
    var html = '<div class="ev-comp-side is-' + role + '" data-comp-side="' + role + '"><div class="ev-comp-side-head"><span class="ev-side-tag">' + role + '</span></div>';
    if (snapshot) {
      // attempt_before_after: all six recorded snapshot fields are surfaced; missing values stay explicitly not recorded.
      if (evSideHas(side, 'verdict')) rows += row('verdict', 'verdict', '<span class="ev-comp-verdict ' + evVerdictClass(side.verdict) + '">' + esc(String(side.verdict)) + '</span>');
      else rows += row('verdict', 'verdict', '<span class="ev-null-val">未记录（not recorded）</span>');
      ['blocking', 'advisory'].forEach(function (k) { rows += evSideHas(side, k) ? row(k, k, evCompValueHtml(side[k])) : row(k, k, '<span class="ev-null-val">未记录（not recorded）</span>'); });
      if (Array.isArray(side.findings)) {
        rows += row('findings', 'findings', '<span class="ev-comp-count">' + side.findings.length + '</span>');
        findingsBlock = '<div class="ev-comp-findings" data-comp-findings="' + role + '"><div class="ev-cf-title">findings 摘要（记录值）</div>' + evCompFindingsList(side.findings) + '</div>';
      } else rows += row('findings', 'findings', '<span class="ev-null-val">未记录（not recorded）</span>');
      if (Array.isArray(side.changedFiles)) {
        var cf = side.changedFiles;
        rows += row('changedFiles', 'changedFiles', '<span class="ev-comp-count">' + cf.length + '</span>' + (cf.length ? '<ul class="ev-cf-list">' + cf.map(function (p) { return '<li><code>' + esc(String(p)) + '</code></li>'; }).join('') + '</ul>' : '<span class="ev-cf-empty"> []</span>'));
      } else rows += row('changedFiles', 'changedFiles', '<span class="ev-null-val">未记录（not recorded）</span>');
      if (evSideHas(side, 'verificationComplete')) rows += row('verificationComplete', 'verificationComplete', '<code class="ev-vc ' + (side.verificationComplete === true ? 'is-true' : side.verificationComplete === false ? 'is-false' : '') + '">' + esc(String(side.verificationComplete)) + '</code>');
      else rows += row('verificationComplete', 'verificationComplete', '<span class="ev-null-val">未记录（not recorded）</span>');
      var known = { verdict: 1, blocking: 1, advisory: 1, findings: 1, changedFiles: 1, verificationComplete: 1 };
      Object.keys(side).sort().forEach(function (k) { if (known[k]) return; var v = side[k]; if (v === undefined) return; rows += row(k, k, evCompValueHtml(v)); });
      return html + '<dl class="ev-comp-fields">' + rows + '</dl>' + findingsBlock + '</div>';
    }
    // legacy attempt_sequence / unknown kind: render only keys actually recorded on this side, no assumed schema.
    var order = ['attempt', 'status', 'verdict', 'blocking', 'advisory']; var seen = {};
    order.forEach(function (k) { if (!Object.prototype.hasOwnProperty.call(side, k)) return; seen[k] = 1; var v = side[k]; if (v === null) rows += row(k, k, '<span class="ev-null-val">null（未记录）</span>'); else if (k === 'verdict') rows += row(k, k, '<span class="ev-comp-verdict ' + evVerdictClass(v) + '">' + esc(String(v)) + '</span>'); else rows += row(k, k, evCompValueHtml(v)); });
    Object.keys(side).sort().forEach(function (k) { if (seen[k]) return; var v = side[k]; if (v === undefined) return; rows += row(k, k, evCompValueHtml(v)); });
    if (!rows) return html + '<div class="ev-notrecorded">此侧没有已记录字段（未记录）。</div></div>';
    return html + '<dl class="ev-comp-fields">' + rows + '</dl></div>';
  }
  function evCompDeltaHtml(c) {
    var b = c.before, a = c.after;
    if (!b || !a || typeof b !== 'object' || typeof a !== 'object') return '';
    var items = [];
    function add(field, label, bv, av) { items.push({ field: field, label: label, b: String(bv), a: String(av) }); }
    if (evSideHas(b, 'verdict') && evSideHas(a, 'verdict') && b.verdict !== a.verdict) add('verdict', 'verdict', b.verdict, a.verdict);
    if (evSideHas(b, 'status') && evSideHas(a, 'status') && b.status !== a.status) add('status', 'status', b.status, a.status);
    ['blocking', 'advisory'].forEach(function (k) { if (typeof b[k] === 'number' && typeof a[k] === 'number' && b[k] !== a[k]) add(k, k, b[k], a[k]); });
    if (Array.isArray(b.findings) && Array.isArray(a.findings) && b.findings.length !== a.findings.length) add('findings-count', 'findings', b.findings.length, a.findings.length);
    if (Array.isArray(b.changedFiles) && Array.isArray(a.changedFiles) && b.changedFiles.length !== a.changedFiles.length) add('changedFiles-count', 'changedFiles（累计）', b.changedFiles.length, a.changedFiles.length);
    if (evSideHas(b, 'verificationComplete') && evSideHas(a, 'verificationComplete') && b.verificationComplete !== a.verificationComplete) add('verificationComplete', 'verificationComplete', b.verificationComplete, a.verificationComplete);
    if (!items.length) return '<div class="ev-comp-delta is-empty">记录值变化：无（仅比较两侧都实际存在的字段）</div>';
    return '<div class="ev-comp-delta"><div class="ev-delta-title">记录值变化（仅两侧都实际存在的字段）</div>' + items.map(function (it) {
      return '<div class="ev-delta-item" data-delta-field="' + esc(it.field) + '"><span class="ev-delta-label">' + esc(it.label) + '</span><span class="ev-delta-b is-before-val">' + esc(it.b) + '</span><span class="ev-delta-arrow" aria-hidden="true">→</span><span class="ev-delta-a is-after-val">' + esc(it.a) + '</span></div>';
    }).join('') + '</div>';
  }
  function evFindingsDeltaHtml(c) {
    var b = c.before, a = c.after;
    if (!b || !a || !Array.isArray(b.findings) || !Array.isArray(a.findings)) return '';
    var allFp = function (arr) { return arr.every(function (f) { return f && typeof f === 'object' && typeof f.fingerprint === 'string'; }); };
    if (!allFp(b.findings) || !allFp(a.findings)) return '';
    var bf = {}, af = {};
    b.findings.forEach(function (f) { bf[f.fingerprint] = f; });
    a.findings.forEach(function (f) { af[f.fingerprint] = f; });
    var removed = Object.keys(bf).filter(function (k) { return !af[k]; }).map(function (k) { return bf[k]; });
    var added = Object.keys(af).filter(function (k) { return !bf[k]; }).map(function (k) { return af[k]; });
    function item(f) {
      var bits = [];
      if (evSideHas(f, 'ruleId')) bits.push(String(f.ruleId));
      if (evSideHas(f, 'severity')) bits.push(String(f.severity));
      return '<code>' + esc(bits.join(' · ') || '(ruleId/severity 未记录)') + '</code> <span class="ev-fd-fp">' + esc(String(f.fingerprint)) + '</span>';
    }
    var html = '<div class="ev-findings-delta" data-ev-findings-delta="1"><div class="ev-fd-title">findings 摘要对照（按已记录 fingerprint 集合，只读）</div>';
    if (!removed.length && !added.length) html += '<div class="ev-fd-none">没有 fingerprint 集合的新增 / 移除（字段级变化见两侧摘要）</div>';
    if (removed.length) html += '<div class="ev-fd-group ev-fd-removed"><div class="ev-fd-group-title">仅 before 有 · ' + removed.length + ' 项</div>' + removed.map(function (f) { return '<div class="ev-fd-item">' + item(f) + '</div>'; }).join('') + '</div>';
    if (added.length) html += '<div class="ev-fd-group ev-fd-added"><div class="ev-fd-group-title">仅 after 有 · ' + added.length + ' 项</div>' + added.map(function (f) { return '<div class="ev-fd-item">' + item(f) + '</div>'; }).join('') + '</div>';
    return html + '</div>';
  }
  function evidenceCompareHtml(node) {
    var ev = state.evidence || {};
    var comps = Array.isArray(ev.comparisons) ? ev.comparisons : [];
    var html = '<div class="ev-subhead"><span>前后对比 / 人审</span><span class="sec-hint">只读记录 · 无 diff/patch 文本</span></div>';
    if (!comps.length) {
      html += '<div class="ev-notrecorded" data-ev-notrecorded="comparisons">comparisons：未记录（not recorded）· 0 条 —— 暂无可对比快照（未捕获 before / after 快照，不推断 file diff）</div>';
    } else {
      html += '<div class="ev-comp-list" data-ev-comparisons="' + comps.length + '">' + comps.map(function (c) {
        c = c || {};
        var kind = String(c.kind || 'comparison');
        var cls = kind === 'attempt_before_after' ? 'is-snapshot' : (kind === 'attempt_sequence' ? 'is-legacy' : 'is-unknown');
        var out = '<div class="ev-comparison ' + cls + '" data-comparison-id="' + esc(c.id || '') + '" data-comparison-kind="' + esc(kind) + '">';
        out += '<div class="ev-comp-head"><span class="ev-comp-label">' + esc(c.label || c.id || 'comparison') + '</span><span class="ev-comp-kind">' + esc(kind) + '</span></div>';
        if (c.id) out += '<code class="ev-comp-id">' + esc(c.id) + '</code>';
        if (c.before === undefined && c.after === undefined) {
          out += '<div class="ev-notrecorded" data-ev-notrecorded="comparison-before-after">before / after：未记录（not recorded）· 暂无可对比快照</div>';
        } else if (c.before && c.after && typeof c.before === 'object' && typeof c.after === 'object' && !Array.isArray(c.before) && !Array.isArray(c.after)) {
          out += evCompDeltaHtml(c);
          out += '<div class="ev-comp-pair">' + evCompSideHtml(c.before, 'before', kind) + '<div class="ev-comp-arrow" aria-hidden="true">→</div>' + evCompSideHtml(c.after, 'after', kind) + '</div>';
          if (kind === 'attempt_before_after') {
            out += evFindingsDeltaHtml(c);
            out += '<div class="ev-comp-legend">before = 本轮开始时状态；after = 本轮验证后状态。changedFiles 是相对 run base 的累计路径（无逐文件状态 / patch 文本）。</div>';
          } else {
            out += '<div class="ev-comp-legacy-note">只读实际字段：' + (kind === 'attempt_sequence' ? '旧 attempt_sequence 只比较相邻 attempt 已记录的 attempt/status/verdict/blocking/advisory（null 原样显示）' : '未知 comparison kind，仅展示 before/after 实际键') + '；未记录 findings / changedFiles / verificationComplete，不推断 file diff。</div>';
          }
        } else {
          var bObj = c.before && typeof c.before === 'object' && !Array.isArray(c.before);
          var aObj = c.after && typeof c.after === 'object' && !Array.isArray(c.after);
          out += '<div class="ev-comp-pair is-single">' + (bObj ? evCompSideHtml(c.before, 'before', kind) : '<div class="ev-notrecorded" data-ev-notrecorded="before">before：未记录（not recorded）</div>') + (aObj ? evCompSideHtml(c.after, 'after', kind) : '<div class="ev-notrecorded" data-ev-notrecorded="after">after：未记录（not recorded）</div>') + '</div>';
          out += '<div class="ev-comp-legacy-note">before / after 不完整：只显示实际记录的一侧，不补齐、不推断。</div>';
        }
        if (c.notes !== undefined && c.notes !== null && c.notes !== '') {
          out += '<details class="ev-comp-notes"><summary>notes · 记录说明</summary><p>' + esc(typeof c.notes === 'string' ? c.notes : evJson(c.notes)) + '</p></details>';
        }
        var knownC = { id: 1, kind: 1, label: 1, before: 1, after: 1, notes: 1 };
        var extras = Object.keys(c).filter(function (k) { return !knownC[k] && c[k] !== undefined && c[k] !== null; }).sort();
        if (extras.length) out += '<details class="ev-comp-extras"><summary>其它实际字段</summary><pre class="ev-json">' + esc(evJson(extras.reduce(function (acc, k) { acc[k] = c[k]; return acc; }, {}))) + '</pre></details>';
        out += '</div>';
        return out;
      }).join('') + '</div>';
    }
    html += evidenceSnapshotHtml(node, comps.length > 0);
    return html;
  }
  function evidenceGapsHtml(node) {
    var ev = state.evidence || {};
    var gaps = Array.isArray(ev.gaps) ? ev.gaps : [];
    var relIds = new Set();
    if (node) { relIds.add(node.id); (Array.isArray(node.childIds) ? node.childIds : []).forEach(function (x) { relIds.add(x); }); }
    var html = '<div class="ev-subhead"><span>证据缺口 gaps</span><span class="sec-count">' + gaps.length + '</span></div>';
    if (!gaps.length) { html += '<div class="ev-done">' + icon('check') + '<span>此投影的 gaps[] 为空（是否充分以实际上游证据为准）。</span></div>'; return html; }
    html += '<div class="ev-gap-list">' + gaps.map(function (g) {
      var kind = String(g.kind || 'gap'); var relation = 'other'; var relLabel = '其它';
      if (!g.nodeId) { relation = 'global'; relLabel = '全局'; }
      else if (node && relIds.has(g.nodeId)) { relation = 'related'; relLabel = '相关'; }
      return '<div class="ev-gap is-' + relation + '" data-ev-gap="' + esc(g.id || '') + '" data-gap-kind="' + esc(kind) + '">' +
        '<div class="ev-gap-head"><span class="ev-gap-kind">' + esc(kind) + '</span><span class="ev-gap-rel">' + relLabel + '</span>' + (g.nodeId ? '<code class="ev-gap-node">' + esc(g.nodeId) + '</code>' : '') + '</div>' +
        '<div class="ev-gap-msg">' + esc(g.message || '') + '</div><div class="ev-gap-id">' + esc(g.id || '') + '</div></div>';
    }).join('') + '</div>';
    return html;
  }
  function evidenceEventHtml(e) {
    var st = String(e.status || 'unknown'); var cls = evStatusClass(st);
    var html = '<div class="ev-event is-' + cls + '" data-ev-id="' + esc(e.id || '') + '">';
    html += '<div class="ev-event-head"><span class="ev-kind-chip">' + esc(e.kind || 'evidence') + '</span><span class="ev-mini-status is-' + cls + '">' + icon(evStatusIcon(st)) + '<span>' + esc(st) + '</span></span></div>';
    if (e.id) html += '<code class="ev-event-id" title="' + esc(e.id) + '">' + esc(e.id) + '</code>';
    var rows = []; var seen = {};
    EV_FIELD_ORDER.forEach(function (k) { if (k === 'id' || !Object.prototype.hasOwnProperty.call(e, k) || seen[k]) return; var v = e[k]; if (v === undefined || v === null) return; seen[k] = 1; rows.push([k, v]); });
    Object.keys(e).sort().forEach(function (k) { if (k === 'id' || seen[k]) return; var v = e[k]; if (v === undefined) return; rows.push([k, v]); });
    html += '<dl class="ev-fields">' + rows.map(function (pair) {
      var v = pair[1]; var s = (v !== null && typeof v === 'object') ? evJson(v) : String(v);
      return '<dt>' + esc(pair[0]) + '</dt><dd>' + (pair[0] === 'summary' || pair[0] === 'message' || pair[0] === 'evidence' ? esc(s) : '<code>' + esc(s) + '</code>') + '</dd>';
    }).join('') + '</dl></div>';
    return html;
  }
  // ── task-36: B4 human review annotations (POST /api/review; local human input, never changes gate verdict) ──
  function currentReviewOf(node) { return node && node.review && typeof node.review === 'object' && !Array.isArray(node.review) ? node.review : null; }
  function reviewDraftFor(node) {
    var id = node && node.id;
    if (!id) return { state: '', note: '' };
    if (reviewDrafts.has(id)) return reviewDrafts.get(id);
    var r = currentReviewOf(node);
    var st = r && (r.state === 'approved' || r.state === 'rejected' || r.state === 'needs_work') ? r.state : '';
    var nt = r && typeof r.note === 'string' ? r.note : '';
    return { state: st, note: nt };
  }
  function selectedEvidenceNodeForReview() {
    if (!D || !state.selected) return null;
    var mod = D.moduleByPath.get(state.selected);
    if (!mod) return null;
    var mt = matchEvidenceModule(mod);
    return mt && mt.node ? mt.node : null;
  }
  function evidenceReviewStateBadgeHtml(review) {
    if (!review) return '<span class="ev-review-state-badge is-unreviewed" data-review-current="unreviewed">未审阅 <span class="ev-rv-en">unreviewed</span></span>';
    var st = typeof review.state === 'string' && review.state ? review.state : 'unknown';
    var cls = /^(approved|rejected|needs_work)$/.test(st) ? st : 'unknown';
    return '<span class="ev-review-state-badge is-' + cls + '" data-review-current="' + esc(st) + '">' + esc(st) + '</span>';
  }
  function evidenceReviewDetailHtml(review) {
    if (!review) return '<div class="ev-rv-empty">尚无人工审阅记录（未审阅）。</div>';
    var h = '';
    if (typeof review.note === 'string' && review.note.length) h += '<div class="ev-rv-line"><span class="ev-rv-k">note</span><span class="ev-rv-note-text">' + esc(review.note) + '</span></div>';
    else h += '<div class="ev-rv-line"><span class="ev-rv-k">note</span><span class="ev-rv-missing">未记录（not recorded）</span></div>';
    if (typeof review.at === 'string' && review.at.length) h += '<div class="ev-rv-line"><span class="ev-rv-k">at</span><code class="ev-rv-at">' + esc(review.at) + '</code></div>';
    else h += '<div class="ev-rv-line"><span class="ev-rv-k">at</span><span class="ev-rv-missing">未记录（not recorded）</span></div>';
    var known = { state: 1, note: 1, at: 1 };
    Object.keys(review).sort().forEach(function (k) { if (known[k]) return; var v = review[k]; if (v === undefined) return; h += '<div class="ev-rv-line"><span class="ev-rv-k">' + esc(k) + '</span><code>' + esc(typeof v === 'object' ? evJson(v) : String(v)) + '</code></div>'; });
    return h;
  }
  function evidenceReviewHtml(node) {
    if (!node || !node.id) return '';
    var review = currentReviewOf(node);
    var draft = reviewDraftFor(node);
    var curState = review ? (typeof review.state === 'string' && review.state ? review.state : 'unknown') : 'unreviewed';
    var saving = reviewSaving !== null;
    var thisSaving = reviewSaving === node.id;
    var err = reviewErrors.get(node.id) || '';
    var gaps = state.evidence && Array.isArray(state.evidence.gaps) ? state.evidence.gaps : [];
    var unreadable = gaps.some(function (g) { return g && g.kind === 'reviews_unreadable'; });
    var h = '<section class="ev-review" id="ev-review" data-ev-review-node="' + esc(node.id) + '" data-review-current="' + esc(curState) + '" data-review-draft="' + esc(draft.state || '') + '" aria-label="人工审阅（只记录，不改变 gate verdict）">';
    h += '<div class="ev-subhead"><span>人工审阅</span><span class="sec-hint">B4 · 只记录</span></div>';
    h += '<div class="ev-review-disclaimer">' + icon('info') + '<span>人工审阅：只记录，不改变 gate verdict（仍以评估/门禁为准）。</span></div>';
    h += '<div class="ev-review-current"><div class="ev-rv-current-top"><span class="ev-rv-k">当前审阅</span>' + evidenceReviewStateBadgeHtml(review) + '</div>' + evidenceReviewDetailHtml(review) + '</div>';
    if (unreadable) h += '<div class="ev-rv-unreadable">' + icon('warning') + '<span>reviews_unreadable：人审存储无法读取，当前审阅显示可能不完整（见 gaps）。</span></div>';
    h += '<div class="ev-rv-form" role="group" aria-labelledby="ev-rv-form-label">';
    h += '<div class="ev-rv-form-label" id="ev-rv-form-label">选择审阅状态 <span class="ev-rv-form-hint">（点击选择；显式保存后生效，不会自动提交）</span></div>';
    h += '<div class="ev-rv-states" role="group" aria-label="审阅状态（草稿）">';
    [['approved', '通过'], ['rejected', '拒绝'], ['needs_work', '需修改'], ['unreviewed', '清除']].forEach(function (pair) {
      var k = pair[0];
      h += '<button type="button" class="ev-rv-state-btn is-' + k + '" data-action="review-pick-state" data-review-state="' + k + '" data-focus-key="review:state:' + k + '" aria-pressed="' + (draft.state === k) + '"' + (saving ? ' disabled' : '') + ' title="选择 ' + k + '（草稿；点击保存后才生效）"><span>' + pair[1] + '</span><span class="ev-rv-en">' + k + '</span></button>';
    });
    h += '</div>';
    var noteDisabled = saving || draft.state === 'unreviewed';
    h += '<label class="ev-rv-note-label" for="review-note">备注 note（可选，最多 4000 字）</label>';
    h += '<textarea id="review-note" class="ev-rv-note" rows="3" maxlength="4000" aria-describedby="ev-rv-count ev-rv-note-hint" placeholder="人审备注（可为空；随审阅记录保存）"' + (noteDisabled ? ' disabled' : '') + '>' + esc(draft.note || '') + '</textarea>';
    var cnt = Array.from(draft.note || '').length;
    h += '<div class="ev-rv-meta"><span id="ev-rv-count" class="ev-rv-count">' + cnt + ' / 4000</span><span id="ev-rv-note-hint" class="ev-rv-note-hint">' + (draft.state === 'unreviewed' ? '清除会移除该节点的 state/note/at；note 不提交。' : (draft.state ? '空 note 合法；不会自动保存。' : '先选择审阅状态；不会自动保存。')) + '</span></div>';
    h += '<div class="ev-rv-actions"><button type="button" id="review-save" class="btn btn-sm ev-rv-save' + (draft.state === 'unreviewed' ? ' is-clear' : '') + '" data-action="review-save" data-focus-key="review:save" aria-label="' + (draft.state === 'unreviewed' ? '清除审阅记录' : '保存人审') + '"' + ((!draft.state || saving) ? ' disabled' : '') + '>' + (thisSaving ? '保存中…' : (draft.state === 'unreviewed' ? '清除审阅' : '保存人审')) + '</button>';
    if (thisSaving) h += '<span class="ev-rv-saving" role="status" aria-live="polite">保存中…（不改变 verdict）</span>';
    h += '</div>';
    if (err) h += '<div class="ev-rv-error" id="ev-rv-error" role="alert" aria-live="assertive">' + icon('warning-fill') + '<div><b>人审保存失败</b><span class="ev-rv-error-msg">' + esc(err) + '</span><span class="ev-rv-error-hint">已保留当前状态选择与 note，可修正后重试。</span></div></div>';
    h += '</div></section>';
    return h;
  }
  function pickReviewState(desired) {
    if (reviewSaving !== null) return;
    if (desired !== 'approved' && desired !== 'rejected' && desired !== 'needs_work' && desired !== 'unreviewed') return;
    var node = selectedEvidenceNodeForReview();
    if (!node) return;
    var cur = reviewDraftFor(node);
    reviewDrafts.set(node.id, { state: desired, note: cur.note || '' });
    reviewErrors.delete(node.id);
    renderInspector();
  }
  function handleReviewNoteInput(el) {
    if (!el || el.id !== 'review-note') return;
    var node = selectedEvidenceNodeForReview();
    if (!node) return;
    var cur = reviewDraftFor(node);
    var text = String(el.value || '');
    if (Array.from(text).length > 4000) { text = Array.from(text).slice(0, 4000).join(''); el.value = text; }
    reviewDrafts.set(node.id, { state: cur.state || '', note: text });
    if (reviewErrors.has(node.id)) reviewErrors.delete(node.id);
    var cnt = document.getElementById('ev-rv-count');
    if (cnt) cnt.textContent = Array.from(text).length + ' / 4000';
  }
  function applyReviewToEvidence(nodeId, review) {
    var idx = getEvidenceIndex();
    var node = idx ? idx.byId.get(nodeId) : null;
    if (!node) return false;
    if (review === null) { try { delete node.review; } catch (e) { node.review = undefined; } }
    else node.review = review;
    return true;
  }
  async function saveReviewForSelected() {
    if (reviewSaving !== null) return;
    var node = selectedEvidenceNodeForReview();
    if (!node) return;
    var nodeId = node.id;
    var draft = reviewDraftFor(node);
    if (!draft.state) return;
    var actionState = draft.state;
    var noteText = draft.note || '';
    var seq = reviewSeq;
    reviewSaving = nodeId;
    reviewErrors.delete(nodeId);
    renderInspector();
    try {
      var payload = { nodeId: nodeId, state: actionState };
      if (actionState !== 'unreviewed') payload.note = noteText;
      var res = await fetch('/api/review', { method: 'POST', headers: { 'Content-Type': 'application/json', Accept: 'application/json' }, body: JSON.stringify(payload) });
      var data = null; try { data = await res.json(); } catch (e) { data = null; }
      if (seq !== reviewSeq) { if (reviewSaving === nodeId) reviewSaving = null; return; }
      if (!res.ok) throw new Error((data && data.error) ? String(data.error) : ('HTTP ' + res.status + (res.statusText ? ' ' + res.statusText : '')));
      if (!data || data.ok !== true || data.nodeId !== nodeId) throw new Error('响应不符合 /api/review（需要 {ok:true, nodeId, review}）');
      var rv = data.review;
      if (rv !== null && (typeof rv !== 'object' || Array.isArray(rv) || typeof rv.state !== 'string')) throw new Error('响应 /api/review 的 review 字段不符合约定（应为 {state,note?,at?}|null）');
      var applied = applyReviewToEvidence(nodeId, rv);
      reviewDrafts.delete(nodeId); reviewErrors.delete(nodeId); reviewSaving = null;
      if (applied) { refreshEvidenceUI(); autoOnEvidenceChanged(); /* task-41 C: review changed evidence → refresh read-only draft preview */ } else await loadEvidence({ run: state.evidenceRun, silent: true });
      showToast(actionState === 'unreviewed' ? '已清除人审：' + nodeId + '（只记录，不改变 verdict）' : '人审已保存：' + actionState + ' · ' + nodeId + '（只记录，不改变 verdict）', 'success');
    } catch (err) {
      if (seq === reviewSeq) {
        reviewSaving = null;
        reviewErrors.set(nodeId, (err && err.message) ? err.message : String(err));
        renderInspector();
      }
    }
  }
  function evidenceInspectorHtml(m) {
    if (state.connection !== 'api') return ''; // offline demo: no evidence API -> no fabricated audit, old demo untouched
    var html = '<div class="insp-section ev-section" id="evidence-section" data-ev-section="' + esc(m.path) + '" data-ev-run="' + esc(state.evidenceRun || '') + '">';
    html += '<div class="sec-head"><span class="sec-ico">' + icon('shield') + '</span><span>审计证据链</span><span class="sep"></span><span class="sec-hint">只读 · /api/evidence</span><button type="button" class="mini-icon-btn ev-refresh" data-action="evidence-reload" data-focus-key="ev:refresh" title="重新读取 /api/evidence 与 /api/runs（只读 artifacts，不运行 agent / commands）" aria-label="刷新证据链">' + icon('refresh') + '</button></div>';
    html += evidenceRunSelectorHtml();
    if (state.evidenceLoading && !state.evidence) {
      html += '<div class="ev-pending" role="status"><span class="fs-spinner" aria-hidden="true"></span><span>正在读取证据链' + (state.evidenceRun ? '（run ' + esc(state.evidenceRun) + '）' : '') + '…</span></div></div>';
      return html;
    }
    if (!state.evidence) {
      html += '<div class="ev-unavailable" role="status">' + icon('warning') + '<div class="ev-unavailable-text"><b>证据链未加载</b>' + (state.evidenceError ? '<span class="ev-error">' + esc(state.evidenceError) + '</span>' : '<span>尚未读取 /api/evidence。</span>') + '<span class="ev-note">旧功能不受影响；不显示审计徽标，不编造证据。</span></div><button type="button" class="btn btn-sm" data-action="evidence-reload">' + icon('refresh') + '<span>重试</span></button></div></div>';
      return html;
    }
    var idx = getEvidenceIndex();
    if (!idx) { html += '<div class="ev-unavailable">' + icon('warning') + '<span>证据数据格式无法建立索引（未显示徽标）。</span></div></div>'; return html; }
    var mt = matchEvidenceModule(m);
    if (!mt.node) {
      html += '<div class="ev-unmatched" role="status">' + icon('warning') + '<div><b>证据链未匹配到此模块</b><span>没有 id / path / label 对应的 <code>kind=module</code> 节点（<code>' + esc(m.id || ('mod:' + m.path)) + '</code>）；不贴审计状态，避免错误归属。</span></div></div>';
      html += evidenceGapsHtml(null);
      html += evidenceCompareHtml(null);
      html += '</div>';
      return html;
    }
    var node = mt.node; var findings = mt.findings; var st = String(node.status || 'unknown'); var cls = evStatusClass(st); var c = evCounts(findings);
    var evIdSet = {}; findings.forEach(function (f) { (Array.isArray(f.evidenceIds) ? f.evidenceIds : []).forEach(function (id) { if (idx.byEvId.has(id)) evIdSet[id] = 1; }); });
    var evCount = Object.keys(evIdSet).length;
    var gaps = Array.isArray(state.evidence.gaps) ? state.evidence.gaps : [];
    var relIds = new Set([node.id].concat(Array.isArray(node.childIds) ? node.childIds : []));
    var relGaps = gaps.filter(function (g) { return g && g.nodeId && relIds.has(g.nodeId); }).length;
    var earlyCompare = Array.isArray(state.evidence.comparisons) && state.evidence.comparisons.length > 0;

    html += '<div class="ev-summary ev-st-' + cls + '">' +
      '<div class="ev-sum-row"><span class="ev-status-badge is-' + cls + '" data-ev-status="' + esc(st) + '" role="status">' + icon(evStatusIcon(st)) + '<span>' + esc(st) + '</span></span>' +
      '<span class="ev-sum-name" title="' + esc(node.label || m.path) + '">' + esc(node.label || m.path) + '</span></div>' +
      '<div class="ev-sum-meta"><span class="ev-meta-item">' + findings.length + ' 个 finding</span><span class="ev-meta-item">' + evCount + ' 条证据</span>' +
      (node.confidence !== undefined && node.confidence !== null ? '<span class="ev-meta-item">confidence ' + esc(String(node.confidence)) + '</span>' : '') +
      '<span class="ev-meta-item' + (gaps.length ? ' is-warn' : '') + '">' + gaps.length + ' 个 gap' + (relGaps ? '（相关 ' + relGaps + '）' : '') + '</span></div>' +
      '<div class="ev-kv"><span>node</span><code>' + esc(node.id) + '</code></div>' +
      '<div class="ev-gap-hint">' + (gaps.length ? icon('warning') + '<span>' + (relGaps ? relGaps + ' 个 gap 与此模块相关' : '有 ' + gaps.length + ' 个证据缺口（全局）') + ' —— 见下方 gaps。</span>' : icon('check') + '<span>gaps[] 为空。</span>') + '</div>' +
      '</div>';

    // task-35: when a run bundle carries real comparisons, surface before/after right below the summary (before audit chain/gaps).
    if (earlyCompare) html += evidenceCompareHtml(node);

    // task-36: B4 human review controls for the selected module node (only local annotation; never changes verdict/findings).
    // For run bundles this comes right after the real before/after comparison, before the audit chain/gaps.
    html += evidenceReviewHtml(node);

    html += '<div class="ev-subhead"><span>审计链</span><span class="ev-chain-flow">module → finding → evidence</span>' +
      (findings.length ? '<span class="ev-chain-actions"><button type="button" class="link-btn" data-action="evidence-expand-all" data-focus-key="ev:expand-all">全部展开</button><button type="button" class="link-btn" data-action="evidence-collapse-all" data-focus-key="ev:collapse-all">全部收起</button></span>' : '') + '</div>';
    if (!findings.length) {
      html += '<div class="ev-no-findings">' + icon('check') + '<span>无 finding 节点 · status <b>' + esc(st) + '</b>。静态投影没有 finding 不等于行为已被测试；请查看 gaps / unknowns。</span></div>';
    } else {
      html += '<div class="ev-chain">' + findings.map(function (fn) {
        var fst = String(fn.status || 'unknown'); var fcls = evStatusClass(fst);
        var key = 'finding:' + fn.id; var open = evidenceUi.expanded.has(key);
        var bodyId = 'ev-body-' + String(fn.id).replace(/[^A-Za-z0-9_-]/g, '-');
        var evIds = Array.isArray(fn.evidenceIds) ? fn.evidenceIds : [];
        var out = '<div class="ev-finding is-' + fcls + '">' +
          '<button type="button" class="ev-finding-row" data-action="evidence-toggle" data-ev-key="' + esc(key) + '" data-focus-key="ev:' + esc(key) + '" aria-expanded="' + open + '" aria-controls="' + esc(bodyId) + '" title="' + esc(fn.label || fn.id) + '">' +
          '<span class="ev-chev" aria-hidden="true">' + icon('chevron-right') + '</span>' + icon(evStatusIcon(fst)) + '<span class="ev-finding-title">' + esc(fn.label || fn.id) + '</span><span class="ev-finding-state">' + esc(fst) + '</span></button>';
        out += '<div class="ev-finding-body" id="' + esc(bodyId) + '"' + (open ? '' : ' hidden') + '>' +
          '<div class="ev-kv"><span>node</span><code>' + esc(fn.id) + '</code></div>' +
          (fn.path ? '<div class="ev-kv"><span>path</span><code>' + esc(fn.path) + '</code></div>' : '') +
          (fn.module ? '<div class="ev-kv"><span>module</span><code>' + esc(fn.module) + '</code></div>' : '') +
          (currentReviewOf(fn) ? '<div class="ev-finding-review" data-ev-finding-review="' + esc(fn.id) + '"><div class="ev-fr-title">finding 人审（只读；编辑控件仅在模块级）</div><div class="ev-fr-badge">' + evidenceReviewStateBadgeHtml(currentReviewOf(fn)) + '</div>' + evidenceReviewDetailHtml(currentReviewOf(fn)) + '</div>' : '') +
          '<div class="ev-evidence-list">' + (evIds.length
            ? evIds.map(function (id) { var e = idx.byEvId.get(id); return e ? evidenceEventHtml(e) : '<div class="ev-missing">证据事件 <code>' + esc(id) + '</code> 未在 evidence[] 中找到（未编造）。</div>'; }).join('')
            : '<div class="ev-missing">此 finding 没有 evidenceIds（未记录任何证据事件；未编造）。</div>') + '</div>' +
          '</div>';
        out += '</div>'; return out;
      }).join('') + '</div>';
    }
    html += evidenceGapsHtml(node);
    if (!earlyCompare) html += evidenceCompareHtml(node);
    html += '<div class="ev-footnote">只读投影 · 不运行 agent / commands · 不重算 verdict。module pass 仅表示该静态投影没有 finding，不代表行为已被测试。</div>';
    html += '</div>';
    return html;
  }
  function evidenceRunLabel(r) {
    if (!r || typeof r !== 'object') return '';
    var parts = [String(r.runId || '')];
    if (r.status !== undefined && r.status !== null && r.status !== '') parts.push(String(r.status));
    if (r.finalVerdict !== undefined && r.finalVerdict !== null && r.finalVerdict !== '') parts.push(String(r.finalVerdict));
    if (typeof r.attempts === 'number') parts.push('attempts ' + r.attempts);
    if (typeof r.attemptsWithBeforeAfter === 'number') parts.push('attemptsWithBeforeAfter ' + r.attemptsWithBeforeAfter);
    return parts.join(' · ');
  }
  function evidenceRunSelectorHtml() {
    var sel = state.evidenceRun || '';
    var runs = Array.isArray(state.runs) ? state.runs : [];
    var found = null;
    runs.forEach(function (r) { if (r && r.runId === sel) found = r; });
    var opts = '<option class="ev-run-option" value=""' + (!sel ? ' selected' : '') + '>当前审计（无 run）</option>';
    runs.forEach(function (r) {
      if (!r || typeof r.runId !== 'string' || !r.runId) return;
      opts += '<option class="ev-run-option" value="' + esc(r.runId) + '"' + (r.runId === sel ? ' selected' : '') + ' title="' + esc(evidenceRunLabel(r)) + '">' + esc(evidenceRunLabel(r)) + '</option>';
    });
    if (sel && !found) opts += '<option class="ev-run-option" value="' + esc(sel) + '" selected>run ' + esc(sel) + '（列表中未找到）</option>';
    var html = '<div class="ev-run-bar" data-ev-run-bar="' + esc(sel) + '">' +
      '<div class="ev-run-top"><label class="ev-run-label" for="ev-run-select">' + icon('history') + '<span>证据范围 / run</span></label><span class="ev-run-count">' + runs.length + ' 个 run</span></div>' +
      '<select id="ev-run-select" class="ev-run-select" aria-label="选择审计证据范围：当前审计或某次 rewrite run" title="' + esc(sel || '当前审计（无 run）') + '"' + (reviewSaving !== null ? ' disabled' : '') + '>' + opts + '</select>';
    if (sel && found) {
      var bits = [];
      if (found.status !== undefined && found.status !== null) bits.push('<span>status <code>' + esc(String(found.status)) + '</code></span>');
      if (found.finalVerdict !== undefined && found.finalVerdict !== null) bits.push('<span>finalVerdict <code>' + esc(String(found.finalVerdict)) + '</code></span>');
      if (found.finalBlocking !== undefined && found.finalBlocking !== null) bits.push('<span>finalBlocking <code>' + esc(String(found.finalBlocking)) + '</code></span>');
      if (typeof found.attempts === 'number') bits.push('<span>attempts <code>' + found.attempts + '</code></span>');
      if (typeof found.attemptsWithBeforeAfter === 'number') bits.push('<span>attemptsWithBeforeAfter <code>' + found.attemptsWithBeforeAfter + '</code></span>');
      if (found.mode !== undefined && found.mode !== null) bits.push('<span>mode <code>' + esc(String(found.mode)) + '</code></span>');
      if (found.stopReason !== undefined && found.stopReason !== null) bits.push('<span>stopReason <code>' + esc(String(found.stopReason)) + '</code></span>');
      html += '<div class="ev-run-meta" data-ev-run-meta="' + esc(found.runId) + '">' + bits.join('') + '</div>';
    } else if (sel && !found) {
      html += '<div class="ev-run-meta is-warn"><span>所选 run <code>' + esc(sel) + '</code> 不在 /api/runs 列表中；仍尝试 GET /api/evidence?run=' + esc(sel) + '（400 时显示错误）。</span></div>';
    }
    if (state.runsLoading) html += '<div class="ev-run-note" role="status"><span class="fs-spinner" aria-hidden="true"></span><span>正在读取 runs…</span></div>';
    else if (state.runsError) html += '<div class="ev-run-note is-warn" role="status">' + icon('warning') + '<span>run 列表未加载：' + esc(state.runsError) + '（当前审计证据仍可用）</span></div>';
    else if (!runs.length) html += '<div class="ev-run-note">尚无 rewrite run；仅当前审计证据。</div>';
    html += '</div>';
    return html;
  }
  async function loadEvidence(opts) {
    opts = opts || {};
    if (state.connection !== 'api') { state.evidence = null; state.evidenceError = ''; state.evidenceLoading = false; return false; }
    var runId = Object.prototype.hasOwnProperty.call(opts, 'run') ? String(opts.run || '') : String(state.evidenceRun || '');
    state.evidenceRun = runId;
    var seq = ++evidenceSeq;
    state.evidenceLoading = true;
    if (opts.clear) {
      state.evidence = null; state.evidenceError = ''; state.evidenceAt = 0;
      state._evIndex = null; state._evIndexFor = null;
      refreshEvidenceUI();
    }
    try {
      var res = await fetch('/api/evidence' + (runId ? ('?run=' + encodeURIComponent(runId)) : ''), { method: 'GET', headers: { Accept: 'application/json' }, cache: 'no-store' });
      var data = null; try { data = await res.json(); } catch (e) { data = null; }
      if (seq !== evidenceSeq) return false;
      if (!res.ok) throw new Error((data && data.error) ? String(data.error) : ('HTTP ' + res.status + (res.statusText ? ' ' + res.statusText : '')));
      if (!data || data.kind !== 'autoatlas.evidence' || !Array.isArray(data.nodes) || !Array.isArray(data.evidence) || !Array.isArray(data.gaps) || !Array.isArray(data.comparisons)) throw new Error('响应不符合 autoatlas.evidence v1（需要 kind=autoatlas.evidence 与 nodes/evidence/gaps/comparisons 数组）');
      state.evidence = data; state.evidenceError = ''; state.evidenceLoading = false; state.evidenceAt = Date.now();
      state._evIndex = null; state._evIndexFor = null;
      refreshEvidenceUI();
      autoOnEvidenceChanged(); // task-41 C: evidence loaded/refreshed/run switched → read-only draft preview refresh
      if (opts.successToast) showToast('证据链已更新' + (runId ? '（run ' + runId + '）' : '（当前审计）') + '：' + data.nodes.length + ' 节点 · ' + data.evidence.length + ' 证据 · ' + data.gaps.length + ' gaps' + (data.comparisons ? ' · ' + data.comparisons.length + ' comparisons' : ''), 'info');
      return true;
    } catch (err) {
      if (seq !== evidenceSeq) return false;
      state.evidenceLoading = false; state.evidence = null; state._evIndex = null; state._evIndexFor = null; state.evidenceAt = 0;
      state.evidenceError = (err && err.message) ? err.message : String(err);
      refreshEvidenceUI();
      autoOnEvidenceUnavailable(); // task-41 C: no evidence → no auto draft/actions; invalidate old preview/approval
      if (!opts.silent) showToast('证据链未加载：' + state.evidenceError + '（旧功能不受影响，未显示审计徽标）', 'warn');
      return false;
    }
  }
  async function loadRuns(opts) {
    opts = opts || {};
    if (state.connection !== 'api') { state.runs = []; state.runsError = ''; state.runsLoading = false; return false; }
    var seq = ++runsSeq;
    state.runsLoading = true;
    try {
      var res = await fetch('/api/runs', { method: 'GET', headers: { Accept: 'application/json' }, cache: 'no-store' });
      var data = null; try { data = await res.json(); } catch (e) { data = null; }
      if (seq !== runsSeq) return false;
      if (!res.ok) throw new Error((data && data.error) ? String(data.error) : ('HTTP ' + res.status + (res.statusText ? ' ' + res.statusText : '')));
      if (!data || !Array.isArray(data.runs)) throw new Error('响应不符合 /api/runs（需要 runs 数组）');
      state.runs = data.runs.filter(function (r) { return r && typeof r === 'object' && typeof r.runId === 'string' && r.runId; });
      state.runsError = ''; state.runsLoading = false;
      refreshEvidenceUI();
      return true;
    } catch (err) {
      if (seq !== runsSeq) return false;
      state.runs = []; state.runsLoading = false;
      state.runsError = (err && err.message) ? err.message : String(err);
      refreshEvidenceUI();
      if (!opts.silent) showToast('run 列表未加载：' + state.runsError + '（审计证据与旧功能不受影响）', 'warn');
      return false;
    }
  }
  async function reloadEvidenceAndRuns(opts) {
    opts = opts || {};
    var ok = await loadEvidence(opts);
    await loadRuns({ silent: true });
    return ok;
  }
  function bindEvidenceUi() {
    document.addEventListener('change', function (e) {
      var t = e.target;
      if (!t || t.id !== 'ev-run-select') return;
      var val = String(t.value || '');
      if (val === state.evidenceRun && state.evidence && !state.evidenceError) return;
      loadEvidence({ run: val, clear: true });
    });
    document.addEventListener('input', function (e) {
      var t = e.target;
      if (t && t.id === 'review-note') handleReviewNoteInput(t);
    });
    bindAutoUi(); // task-41 C: auto draft inputs/approval checkbox
  }
  function refreshEvidenceUI() {
    if (!D || !state.ready) return;
    renderCanvas();
    renderInspector();
    drawEdges();
    scheduleEdges();
  }

  // ── task-41 C: evidence-driven auto prompt draft / explicit apply / approval-gated auto-rewrite ──
  // Default: read-only preview (POST /api/auto/draft write:false). Explicit buttons: save draft (write:true,
  // draft dir only) → apply (active prompt only, no agent) → check approval → run (isolated rewrite).
  function autoResetState() {
    autoUi.epoch += 1; autoUi.seq += 1;
    autoUi.loading = false; autoUi.draft = null; autoUi.previewError = '';
    autoUi.savingDraft = false; autoUi.applying = false; autoUi.savedHash = ''; autoUi.savedId = ''; autoUi.applied = null;
    autoUi.approvalChecked = false; autoUi.running = false; autoUi.runError = ''; autoUi.runWarning = ''; autoUi.runResult = null;
    autoUi.actionError = ''; autoUi.actionKind = ''; autoUi.openStep = 1;
    autoUi.inputs = { agentCmd: '', maxAttempts: '2', maxTotalSeconds: '900', maxChangedFiles: '20', runCommands: false };
  }
  function autoOnEvidenceChanged() {
    if (state.connection !== 'api' || !state.evidence || !D) { autoOnEvidenceUnavailable(); return; }
    autoPreview({ auto: true });
  }
  function autoOnEvidenceUnavailable() {
    autoUi.seq += 1;
    autoUi.loading = false; autoUi.draft = null; autoUi.previewError = '';
    autoUi.savedHash = ''; autoUi.savedId = ''; autoUi.applied = null; autoUi.approvalChecked = false;
    autoUi.actionError = ''; autoUi.actionKind = '';
    renderInspector();
  }
  function autoDraftIsSaved() { return !!(autoUi.draft && autoUi.savedHash === autoUi.draft.hash && autoUi.savedId === autoUi.draft.id); }
  function autoAppliedCurrent() {
    return !!(autoUi.applied && autoUi.draft && autoUi.applied.id === autoUi.draft.id && autoUi.applied.hash === autoUi.draft.hash && autoUi.applied.evidenceHash === autoUi.draft.evidenceHash);
  }
  function autoIsBusy() { return autoUi.loading || autoUi.savingDraft || autoUi.applying || autoUi.running; }
  function autoRunLimits() {
    var a = String(autoUi.inputs.maxAttempts == null ? '' : autoUi.inputs.maxAttempts).trim();
    var t = String(autoUi.inputs.maxTotalSeconds == null ? '' : autoUi.inputs.maxTotalSeconds).trim();
    var f = String(autoUi.inputs.maxChangedFiles == null ? '' : autoUi.inputs.maxChangedFiles).trim();
    var ma = Number(a), mt = Number(t), mf = Number(f);
    var okA = /^\d+$/.test(a) && ma >= 1 && ma <= 5;
    var okT = t !== '' && isFinite(mt) && mt > 0 && mt <= 3600;
    var okF = /^\d+$/.test(f) && mf >= 1 && mf <= 200;
    return { ok: okA && okT && okF, maxAttempts: ma, maxTotalSeconds: mt, maxChangedFiles: mf, okA: okA, okT: okT, okF: okF };
  }
  function autoRunReady() {
    return !!(autoUi.draft && !autoIsBusy() && !autoUi.previewError && autoDraftIsSaved() && autoAppliedCurrent() && autoRunLimits().ok && autoUi.approvalChecked);
  }
  function autoRunReasonText() {
    if (autoUi.running) return '运行中…仅本地隔离副本；完成后自动刷新 evidence + runs。';
    if (autoUi.loading) return '正在更新只读草稿预览…';
    if (autoUi.savingDraft) return '正在保存草稿…';
    if (autoUi.applying) return '正在 apply 到 active prompt…';
    if (autoUi.previewError) return '预览失败：请先重试预览。';
    if (!autoUi.draft) return '尚无草稿预览。';
    if (!autoDraftIsSaved()) return '需先「保存草稿」（只写草稿区）。';
    if (!autoAppliedCurrent()) return '需先显式「应用此草稿」（写 active prompt）。';
    if (!autoRunLimits().ok) return '上限无效：maxAttempts 1..5 · maxTotalSeconds (0,3600] · maxChangedFiles 1..200。';
    if (!autoUi.approvalChecked) return '需勾选「我已审阅并批准」后才可运行。';
    return '已就绪：仅本地；批准后才 POST /api/auto/rewrite。';
  }
  function autoUpdateAutoRunControl() {
    var btn = document.getElementById('auto-run');
    if (!btn) return;
    btn.disabled = !autoRunReady();
    btn.title = autoRunReady() ? 'POST /api/auto/rewrite（批准后才运行；隔离副本）' : autoRunReasonText();
    var rsn = document.getElementById('auto-run-reason');
    if (rsn) rsn.textContent = autoRunReasonText();
  }
  function bindAutoUi() {
    document.addEventListener('input', function (e) {
      var t = e.target; if (!t || !t.id) return;
      if (t.id === 'auto-agent-cmd') { autoUi.inputs.agentCmd = t.value; autoUpdateAutoRunControl(); }
      else if (t.id === 'auto-max-attempts') { autoUi.inputs.maxAttempts = t.value; autoUpdateAutoRunControl(); }
      else if (t.id === 'auto-max-total-seconds') { autoUi.inputs.maxTotalSeconds = t.value; autoUpdateAutoRunControl(); }
      else if (t.id === 'auto-max-changed-files') { autoUi.inputs.maxChangedFiles = t.value; autoUpdateAutoRunControl(); }
    });
    document.addEventListener('change', function (e) {
      var t = e.target; if (!t || !t.id) return;
      if (t.id === 'auto-approve') { autoUi.approvalChecked = !!t.checked; renderInspector(); }
      else if (t.id === 'auto-run-commands') { autoUi.inputs.runCommands = !!t.checked; }
    });
  }
  function autoShortHash(s) { s = String(s || ''); return s.length > 16 ? s.slice(0, 12) + '…' : s; }
  // task-45: progressive 3-step wizard helpers (constant compact header + accordion steps; business logic untouched)
  function autoHash12(d) { return d && typeof d.hash === 'string' ? d.hash.slice(0, 12) : ''; }
  function autoStepStates() {
    var saved = autoDraftIsSaved(), applied = autoAppliedCurrent();
    return { s1: (saved || applied) ? 'done' : 'current', s2: applied ? 'done' : (saved ? 'current' : 'pending'), s3: applied ? (autoUi.runResult ? 'done' : 'current') : 'pending' };
  }
  function autoPhaseInfo() {
    var d = autoUi.draft, saved = autoDraftIsSaved(), applied = autoAppliedCurrent();
    var phase, label;
    if (autoUi.previewError) { phase = 'error'; label = '预览失败'; }
    else if (autoUi.running) { phase = 'running'; label = '运行中…'; }
    else if (autoUi.savingDraft) { phase = 'saving'; label = '保存草稿中…'; }
    else if (autoUi.applying) { phase = 'applying'; label = 'Apply 中…'; }
    else if (autoUi.loading) { phase = 'loading'; label = d ? '更新预览中…' : '生成预览中…'; }
    else if (!d) { phase = 'empty'; label = '等待预览'; }
    else if (applied) { if (autoUi.runResult) { phase = 'result'; label = '运行完成 · exitCode ' + autoUi.runResult.exitCode; } else { phase = 'applied'; label = '已 Apply · 待批准'; } }
    else if (saved) { phase = 'saved'; label = '草稿已保存 · 待 Apply'; }
    else { phase = 'preview'; label = '待审阅 · 只读'; }
    return { phase: phase, label: label };
  }
  function autoNextStepText() {
    var saved = autoDraftIsSaved(), applied = autoAppliedCurrent();
    if (autoUi.previewError) return '修正证据后重试预览';
    if (autoUi.loading) return '更新只读预览…';
    if (autoUi.savingDraft) return '保存草稿中…';
    if (autoUi.applying) return 'Apply 中…';
    if (autoUi.running) return '运行中…等待 exitCode / runId';
    if (!autoUi.draft) return '生成只读预览';
    if (!saved) return '点「保存草稿」（只写草稿区）';
    if (!applied) return '点「应用此草稿」（写 active prompt）';
    if (autoUi.runResult) return '查看结果与新 run before/after 对比';
    if (!autoUi.approvalChecked) return '勾选批准 → 点「批准并运行」';
    if (!autoRunLimits().ok) return '检查高级限制';
    return '已就绪：点「批准并运行」';
  }
  function autoSetOpenStep(step, force) {
    if (!autoUi.draft) return;
    if (step !== 1 && step !== 2 && step !== 3) return;
    autoUi.openStep = force ? step : (autoUi.openStep === step ? 0 : step);
    renderInspector();
  }
  function autoStepRailHtml(num, label, st) {
    var sym = st === 'done' ? '✓' : (st === 'current' ? '●' : '○');
    var stTxt = st === 'done' ? '已完成' : (st === 'current' ? '当前' : '待办');
    return '<span class="auto-step is-' + st + (st === 'current' ? ' is-current' : '') + '" role="listitem" aria-label="Step ' + num + ' ' + esc(label) + '：' + stTxt + '"><span class="auto-step-num" aria-hidden="true">' + sym + ' ' + num + '</span><span class="auto-step-name">' + esc(label) + '</span></span>';
  }
  function autoStepHeadHtml(num, label, state, open) {
    var stTxt = state === 'done' ? '已完成 ✓' : (state === 'current' ? '当前' : '待办');
    return '<button type="button" class="auto-step-head" id="auto-step-' + num + '-head" data-action="auto-open-step" data-step="' + num + '" data-focus-key="auto:step:' + num + '" aria-expanded="' + (open ? 'true' : 'false') + '" aria-controls="auto-step-' + num + '-body"><span class="auto-step-caret" aria-hidden="true">' + (open ? '▾' : '▸') + '</span><span class="auto-step-index" aria-hidden="true">' + num + '</span><span class="auto-step-title">' + esc(label) + '</span><span class="auto-step-status">' + stTxt + '</span></button>';
  }
  function autoPanelHtml() {
    if (state.connection !== 'api' || !state.evidence || !D) return '';
    var d = autoUi.draft, busy = autoIsBusy();
    var saved = autoDraftIsSaved(), applied = autoAppliedCurrent();
    var stName = autoUi.previewError ? 'error' : (busy ? 'busy' : (d ? (applied ? 'applied' : (saved ? 'saved' : 'preview')) : 'empty'));
    var ph = autoPhaseInfo(), states = autoStepStates();
    var defaultStep = !d ? 0 : (applied ? 3 : (saved ? 2 : 1));
    var openStep = !d ? 0 : (autoUi.openStep == null ? defaultStep : autoUi.openStep);
    if ([0, 1, 2, 3].indexOf(openStep) < 0) openStep = defaultStep;
    var activeStep = applied ? 3 : (saved ? 2 : 1);
    var shortHash = autoHash12(d);
    var blockedN = d ? (d.blockedFindingCount == null ? (Array.isArray(d.blockers) ? d.blockers.length : 0) : d.blockedFindingCount) : 0;
    var scopeN = d ? (d.scope || []).length : 0;
    var advN = d ? (d.advisoryFindingCount == null ? 0 : d.advisoryFindingCount) : 0;
    var gapsN = d ? (d.gaps || []).length : 0;
    var unkN = d ? (d.unknowns || []).length : 0;
    var h = '<section class="insp-section auto-section" id="auto-section" data-auto-state="' + stName + '" data-auto-phase="' + ph.phase + '" data-auto-step="' + defaultStep + '" data-auto-open-step="' + openStep + '" data-auto-draft-id="' + esc(d ? d.id : '') + '" data-auto-draft-hash="' + esc(d ? d.hash : '') + '" data-auto-evidence-hash="' + esc(d ? (d.evidenceHash || '') : '') + '" data-auto-saved="' + (saved ? '1' : '0') + '" data-auto-applied="' + (applied ? '1' : '0') + '" data-auto-approval="' + (autoUi.approvalChecked ? '1' : '0') + '" aria-label="证据驱动草稿与批准运行（三步向导；仅本地，默认只读）">';
    h += '<div class="sec-head auto-head"><span class="sec-ico">' + icon('bolt') + '</span><span>证据驱动草稿 / Auto Rewrite</span><span class="auto-status-pill is-' + ph.phase + '" data-auto-status="' + ph.phase + '" title="' + esc(ph.label) + '">' + esc(ph.label) + '</span><button type="button" class="mini-icon-btn auto-refresh-btn" data-action="auto-preview" data-focus-key="auto:refresh" title="重新生成只读预览（POST /api/auto/draft write:false；不写盘、不运行 agent）" aria-label="重新生成只读预览"' + (busy ? ' disabled' : '') + '>' + icon('refresh') + '</button></div>';
    h += '<div class="auto-steps auto-rail" role="list" aria-label="三步向导：1 审阅草稿 → 2 保存并应用 → 3 批准并运行">' + autoStepRailHtml(1, '审阅草稿', states.s1) + '<span class="auto-step-arrow" aria-hidden="true">→</span>' + autoStepRailHtml(2, '保存并应用', states.s2) + '<span class="auto-step-arrow" aria-hidden="true">→</span>' + autoStepRailHtml(3, '批准并运行', states.s3) + '</div>';
    h += '<div class="auto-guide-top"><div class="auto-guide-line"><span class="auto-guide-k">hash</span>' + (d ? '<button type="button" class="auto-short-hash-btn" data-action="auto-copy-hash" data-focus-key="auto:copy-short" title="点击复制完整 hash：' + esc(d.hash) + '" aria-label="复制完整草稿 hash（当前显示前 12 位 ' + esc(shortHash) + '）"><code>' + esc(shortHash) + '</code>' + icon('copy') + '</button><span class="auto-mini-stats"><span>blockers <b>' + esc(String(blockedN)) + '</b></span><span class="auto-dot" aria-hidden="true">·</span><span>scope <b>' + esc(String(scopeN)) + '</b></span></span>' : '<span class="auto-short-empty">—</span>') + '</div>' + (d ? '<div class="auto-guide-line auto-guide-next"><span class="auto-guide-k">下一步</span><span class="auto-next-text" id="auto-next-hint">' + esc(autoNextStepText()) + '</span></div>' : '') + '</div>';
    if (autoUi.loading) h += '<div class="auto-loading" role="status" aria-live="polite"><span class="auto-spinner" aria-hidden="true"></span><span>' + (d ? '证据变化：正在自动更新只读草稿预览…（write:false；不写盘、不运行 agent）' : '正在生成只读草稿预览…（write:false；不写盘、不运行 agent）') + '</span></div>';
    if (autoUi.previewError) h += '<div class="auto-error auto-preview-error" role="alert" aria-live="assertive">' + icon('warning-fill') + '<div><b>无法生成草稿预览</b><span class="auto-error-msg">' + esc(autoUi.previewError) + '</span><span class="auto-error-hint">后端原文；未伪造草稿，未写盘，未运行 agent。请修正证据（如先重新 audit/assess）后重试。</span><button type="button" class="btn btn-sm auto-retry-btn" data-action="auto-preview" data-focus-key="auto:retry">重试预览</button></div></div>';
    if (!d && !autoUi.previewError && !autoUi.loading) h += '<div class="auto-placeholder">尚无草稿预览。<button type="button" class="link-btn" data-action="auto-preview" data-focus-key="auto:placeholder-refresh">生成只读预览</button>（不写盘、不运行 agent）</div>';
    if (d) {
      h += '<div class="auto-draft" data-auto-draft="1">';
      // ── STEP 1: 审阅草稿 ───────────────────────────────────────────────
      h += '<section class="auto-step-card auto-step-card-1' + (openStep === 1 ? ' is-open' : '') + '" id="auto-step-1" data-auto-step-status="' + states.s1 + '">' + autoStepHeadHtml(1, '审阅草稿', states.s1, openStep === 1);
      h += '<div class="auto-step-body" id="auto-step-1-body" role="region" aria-labelledby="auto-step-1-head"' + (openStep === 1 ? '' : ' hidden') + '>';
      h += '<div class="auto-intro">无 LLM：按当前审计证据<b>确定性模板</b>只读预览；保存只写草稿区，apply 才写 active prompt；都<b>不运行 agent</b>；仅本地 / CI 永不自动修。</div>';
      h += '<div class="auto-draft-head"><span class="auto-lbl">只读预览 · PromptDraft</span><span class="auto-verdict">' + esc(String(d.verdict == null ? '' : d.verdict)) + '</span><span class="auto-readonly-note">未写 active · 未运行 agent</span></div>';
      h += '<div class="auto-actions-row auto-step1-actions"><button type="button" id="auto-save-draft" class="btn btn-sm auto-btn-save" data-action="auto-save" data-focus-key="auto:save" title="POST /api/auto/draft {id, write:true}：只写 .autoatlas/auto/prompts/<id>.{md,json}；不改 active、不运行 agent"' + ((busy || saved) ? ' disabled' : '') + '>' + (autoUi.savingDraft ? '保存中…' : (saved ? '草稿已保存 ✓' : '保存草稿')) + '</button><span class="auto-inline-note">' + (saved ? '草稿已保存 ✓ · 已进入 Step 2' : '只写草稿区；保存后自动进入 Step 2') + '</span></div>';
      h += '<div class="auto-step-hint">' + (!saved ? '① 保存草稿（只写草稿区）→ ② 显式 Apply（写 active）→ ③ 勾选批准才运行；不自动保存/apply/运行。' : '草稿已保存（当前 hash）。Step 2 中继续显式 Apply；不运行 agent。') + '</div>';
      if (saved) h += '<div class="auto-step-next-row"><button type="button" class="btn btn-sm auto-next-btn" data-action="auto-open-step" data-step="2" data-force="1" data-focus-key="auto:next-from1">下一步：保存并应用 →</button><span class="auto-next-note">Step 2 里继续显式 Apply；不会自动执行。</span></div>';
      if (autoUi.actionError && autoUi.actionKind !== 'apply') h += '<div class="auto-error auto-action-error" role="alert" aria-live="assertive">' + icon('warning-fill') + '<div><b>保存草稿失败</b><span class="auto-error-msg">' + esc(autoUi.actionError) + '</span><span class="auto-error-hint">已保留草稿与输入；若为 stale / hash mismatch，请重新预览、保存并 apply 当前 hash。</span></div></div>';
      h += '<div class="auto-kv"><span class="auto-k">id</span><code class="auto-id">' + esc(String(d.id || '')) + '</code></div>';
      h += '<div class="auto-kv auto-kv-hash"><span class="auto-k">hash</span><code class="auto-hash" id="auto-draft-hash" title="完整草稿 prompt sha256（批准时精确匹配）">' + esc(String(d.hash || '')) + '</code><button type="button" class="mini-icon-btn auto-copy-btn" data-action="auto-copy-hash" data-focus-key="auto:copy-hash" title="复制完整草稿 hash" aria-label="复制完整草稿 hash">' + icon('copy') + '</button></div>';
      h += '<div class="auto-kv auto-kv-hash"><span class="auto-k">evidenceHash</span><code class="auto-evhash" title="生成草稿时的 evidence bundle sha256；证据变化会使草稿/批准失效">' + esc(String(d.evidenceHash || '')) + '</code></div>';
      if (typeof d.generatedAt === 'string' && d.generatedAt) h += '<div class="auto-kv"><span class="auto-k">generatedAt</span><code>' + esc(d.generatedAt) + '</code></div>';
      h += '<div class="auto-stat-row"><span class="auto-stat is-blocked">blocked findings <b>' + esc(String(blockedN)) + '</b></span><span class="auto-stat">advisory <b>' + esc(String(advN)) + '</b></span><span class="auto-stat">scope <b>' + esc(String(scopeN)) + '</b></span><span class="auto-stat">gaps <b>' + esc(String(gapsN)) + '</b></span><span class="auto-stat">unknowns <b>' + esc(String(unkN)) + '</b></span></div>';
      h += '<div class="auto-block"><div class="auto-block-title">SCOPE <span class="auto-count">' + scopeN + ' files</span><span class="auto-block-hint">只来自带 file 的 blocked findings；advisory / gaps / unknowns 不进入 scope</span></div>';
      if ((d.scope || []).length) { h += '<ul class="auto-scope-list">' + d.scope.map(function (s) { return '<li><code>' + esc(String(s)) + '</code></li>'; }).join('') + '</ul>'; } else { h += '<div class="auto-empty">（scope 为空）</div>'; }
      h += '</div>';
      if (Array.isArray(d.blockers) && d.blockers.length) {
        h += '<div class="auto-block"><div class="auto-block-title">BLOCKERS <span class="auto-count">' + d.blockers.length + '</span></div><div class="auto-blockers">';
        d.blockers.forEach(function (b) {
          b = b && typeof b === 'object' ? b : {};
          h += '<div class="auto-blocker"><span class="auto-rule">' + esc(String(b.ruleId || b.nodeId || 'blocker')) + '</span>' + (b.severity ? '<span class="auto-sev">' + esc(String(b.severity)) + '</span>' : '') + (b.file ? '<code class="auto-bfile">' + esc(String(b.file)) + (b.line != null ? ':' + esc(String(b.line)) : '') + '</code>' : '') + (b.fingerprint ? '<span class="auto-fp" title="' + esc(String(b.fingerprint)) + '">' + esc(autoShortHash(b.fingerprint)) + '</span>' : '') + '</div>';
        });
        h += '</div></div>';
      }
      h += '<details class="auto-more auto-facts-details" id="auto-facts-details"><summary><span class="auto-more-title">gaps ' + gapsN + ' / unknowns ' + unkN + ' 详情</span><span class="auto-more-hint">限制，不是 blocker；不会进入 scope · 默认折叠</span></summary><div class="auto-more-body">';
      h += '<div class="auto-block"><div class="auto-block-title">GAPS <span class="auto-count">' + gapsN + '</span><span class="auto-block-hint">限制，不是 blocker；不会加入 scope</span></div>';
      if (Array.isArray(d.gaps) && d.gaps.length) { h += '<ul class="auto-gaps">' + d.gaps.map(function (g) { g = g && typeof g === 'object' ? g : {}; return '<li class="auto-gap" data-auto-gap-kind="' + esc(String(g.kind || '')) + '"><b>' + esc(String(g.kind || 'gap')) + '</b> ' + (g.message ? '<span>' + esc(String(g.message)) + '</span>' : '') + '</li>'; }).join('') + '</ul>'; } else { h += '<div class="auto-empty">gaps[] 为空</div>'; }
      h += '</div>';
      h += '<div class="auto-block"><div class="auto-block-title">UNKNOWNS <span class="auto-count">' + unkN + '</span></div>';
      if (Array.isArray(d.unknowns) && d.unknowns.length) { h += '<ul class="auto-unknowns">' + d.unknowns.map(function (u) { return '<li>' + esc(typeof u === 'string' ? u : JSON.stringify(u)) + '</li>'; }).join('') + '</ul>'; } else { h += '<div class="auto-empty">unknowns[] 为空</div>'; }
      h += '</div></div></details>';
      h += '<details class="auto-more auto-prompt-details" id="auto-prompt-details"><summary><span class="auto-more-title">完整 Prompt · ' + String(d.prompt || '').length + ' chars</span><span class="auto-more-hint">只读预览 · 默认折叠 · 展开后可滚动 · active 需人工 Apply</span></summary><pre class="auto-prompt" id="auto-prompt-pre" tabindex="0" aria-label="完整 prompt 预览（可滚动）">' + esc(String(d.prompt || '')) + '</pre></details>';
      h += '</div></section>';

      // ── STEP 2: 保存并应用 ─────────────────────────────────────────────
      h += '<section class="auto-step-card auto-step-card-2' + (openStep === 2 ? ' is-open' : '') + '" id="auto-step-2" data-auto-step-status="' + states.s2 + '">' + autoStepHeadHtml(2, '保存并应用', states.s2, openStep === 2);
      h += '<div class="auto-step-body" id="auto-step-2-body" role="region" aria-labelledby="auto-step-2-head"' + (openStep === 2 ? '' : ' hidden') + '>';
      if (!saved) h += '<div class="auto-step-pending-note">' + icon('lock') + '<span>先完成 Step 1「保存草稿」；保存成功会自动切到本步并出现可用的 Apply。未保存前 Apply 保持禁用（不会自动保存）。</span></div>';
      if (saved) h += '<div class="auto-saved" data-auto-saved-hash="' + esc(String(d.hash || '')) + '"><div class="auto-saved-title">' + icon('check') + '<span>草稿已保存 · written:true</span></div><div class="auto-kv"><span class="auto-k">draft files</span><code>.autoatlas/auto/prompts/' + esc(String(d.id || '')) + '.{md,json}</code></div><div class="auto-kv"><span class="auto-k">hash</span><code>' + esc(String(d.hash || '')) + '</code></div><div class="auto-saved-note">保存成功记录：只写草稿区；active prompt 未改、agent 未运行。</div></div>';
      h += '<div class="auto-actions-row"><button type="button" id="auto-apply-draft" class="btn btn-sm auto-btn-apply" data-action="auto-apply" data-focus-key="auto:apply" title="POST /api/auto/apply {id,hash}：把已保存草稿复制到 active prompt；不运行 agent"' + ((busy || !saved || applied) ? ' disabled' : '') + '>' + (autoUi.applying ? '应用中…' : (applied ? '已应用 ✓' : '应用此草稿（写入 active prompt）')) + '</button><span class="auto-inline-note">' + (applied ? '已 apply ✓ · 已进入 Step 3' : (saved ? '只写 active prompt；不运行 agent；成功自动进入 Step 3' : '等待 Step 1 保存草稿')) + '</span></div>';
      h += '<div class="auto-step-hint">' + (applied ? '已 apply 当前 hash 到 active prompt；Step 3 中再显式勾选批准并运行（不会自动运行）。' : (saved ? '草稿已保存（当前 hash）。② 仍需显式「应用此草稿」写入 active prompt；apply 不运行 agent；成功自动进入 Step 3。' : '尚未保存。Step 1 的「保存草稿」只写草稿区；这里不会自动 apply。')) + '</div>';
      if (applied) h += '<div class="auto-step-next-row"><button type="button" class="btn btn-sm auto-next-btn" data-action="auto-open-step" data-step="3" data-force="1" data-focus-key="auto:next-from2">下一步：批准并运行 →</button><span class="auto-next-note">Step 3 里仍需手动勾选批准 + 点运行。</span></div>';
      if (autoUi.actionError && autoUi.actionKind === 'apply') h += '<div class="auto-error auto-action-error" role="alert" aria-live="assertive">' + icon('warning-fill') + '<div><b>Apply 失败</b><span class="auto-error-msg">' + esc(autoUi.actionError) + '</span><span class="auto-error-hint">已保留草稿与输入；若为 stale / hash mismatch，请重新预览、保存并 apply 当前 hash。</span></div></div>';
      h += '</div></section>';

      // ── STEP 3: 批准并运行 ─────────────────────────────────────────────
      h += '<section class="auto-step-card auto-step-card-3' + (openStep === 3 ? ' is-open' : '') + '" id="auto-step-3" data-auto-step-status="' + states.s3 + '">' + autoStepHeadHtml(3, '批准并运行', states.s3, openStep === 3);
      h += '<div class="auto-step-body" id="auto-step-3-body" role="region" aria-labelledby="auto-step-3-head"' + (openStep === 3 ? '' : ' hidden') + '>';
      if (!applied) h += '<div class="auto-step-pending-note">' + icon('lock') + '<span>Step 3 仅在 apply 当前 hash 后可用；以下控件在 apply 前保持禁用，防止旧 hash / 未 apply 时批准。</span></div>';
      if (applied) {
        var ar = autoUi.applied || {};
        h += '<details class="auto-applied auto-applied-details" id="auto-applied-details" data-auto-applied-hash="' + esc(String(ar.hash || '')) + '"><summary><span class="auto-applied-title">' + icon('check') + '<span>已 apply · AppliedRecord</span><code class="auto-applied-at">' + esc(String(ar.appliedAt || '')) + '</code></span><span class="auto-applied-brief"><span>hash <code class="auto-applied-hash" title="' + esc(String(ar.hash || '')) + '">' + esc(String(ar.hash || '').slice(0, 12)) + '…</code></span>' + (ar.activePrompt ? '<span>active <code class="auto-active-path" title="' + esc(String(ar.activePrompt)) + '">' + esc(String(ar.activePrompt)) + '</code></span>' : '') + '</span></summary><div class="auto-more-body">';
        h += '<div class="auto-kv"><span class="auto-k">hash</span><code>' + esc(String(ar.hash || '')) + '</code></div>';
        h += '<div class="auto-kv"><span class="auto-k">appliedAt</span><code>' + esc(String(ar.appliedAt || '')) + '</code></div>';
        if (ar.appliedBy) h += '<div class="auto-kv"><span class="auto-k">appliedBy</span><code>' + esc(String(ar.appliedBy)) + '</code></div>';
        if (ar.activePrompt) h += '<div class="auto-kv"><span class="auto-k">activePrompt</span><code>' + esc(String(ar.activePrompt)) + '</code></div>';
        if (ar.draftPrompt) h += '<div class="auto-kv"><span class="auto-k">draftPrompt</span><code>' + esc(String(ar.draftPrompt)) + '</code></div>';
        if (ar.evidenceHash) h += '<div class="auto-kv"><span class="auto-k">evidenceHash</span><code>' + esc(String(ar.evidenceHash)) + '</code></div>';
        h += '</div></details>';
      }
      h += '<div class="auto-approve-form" id="auto-approve-form">';
      h += '<div class="auto-subhead">批准并运行 auto-rewrite <span class="auto-sub-hint">仅本地 · 隔离副本 · 不 in-place</span></div>';
      h += '<div class="auto-safety">' + icon('shield') + '<span>仅本地 · 隔离 <code>workspace</code>（isolated）· 不 in-place / 不自动合并 / 不 commit · <b>CI 永不自动修</b> · 未点运行绝不调 agent。</span></div>';
      h += '<label class="auto-label" for="auto-agent-cmd">Agent 命令 agentCmd</label><input type="text" id="auto-agent-cmd" class="auto-input auto-agent-cmd" data-focus-key="auto:agent" autocomplete="off" spellcheck="false" placeholder=\'例如 node "C:\\path\\to\\fake-agent.js"\' value="' + esc(String(autoUi.inputs.agentCmd || '')) + '"' + (busy ? ' disabled' : '') + ' aria-describedby="auto-agent-hint">';
      h += '<div class="auto-hint" id="auto-agent-hint">可留空：后端 <code>ATLAS_AGENT_CMD</code> 回退；否则 400（不启动 agent）。命令原样交给本机 agent 运行器。</div>';
      h += '<details class="auto-more auto-advanced" id="auto-advanced" title="当前 maxAttempts / maxTotalSeconds / maxChangedFiles；默认 2 / 900 / 20"><summary><span class="auto-more-title">高级限制 · attempts <b>' + esc(String(autoUi.inputs.maxAttempts)) + '</b> / total <b>' + esc(String(autoUi.inputs.maxTotalSeconds)) + '</b>s / files <b>' + esc(String(autoUi.inputs.maxChangedFiles)) + '</b> · runCommands <b>' + (autoUi.inputs.runCommands ? '开' : '关') + '</b></span><span class="auto-more-hint">默认 2 / 900 / 20 · 点开修改</span></summary><div class="auto-more-body">';
      h += '<div class="auto-limits"><div class="auto-limit"><label for="auto-max-attempts">maxAttempts <span>1..5</span></label><input type="number" id="auto-max-attempts" class="auto-input" data-focus-key="auto:maxAttempts" min="1" max="5" step="1" inputmode="numeric" value="' + esc(String(autoUi.inputs.maxAttempts)) + '"' + (busy ? ' disabled' : '') + '></div><div class="auto-limit"><label for="auto-max-total-seconds">maxTotalSeconds <span>≤3600</span></label><input type="number" id="auto-max-total-seconds" class="auto-input" data-focus-key="auto:maxTotalSeconds" min="1" max="3600" step="1" inputmode="numeric" value="' + esc(String(autoUi.inputs.maxTotalSeconds)) + '"' + (busy ? ' disabled' : '') + '></div><div class="auto-limit"><label for="auto-max-changed-files">maxChangedFiles <span>1..200</span></label><input type="number" id="auto-max-changed-files" class="auto-input" data-focus-key="auto:maxChangedFiles" min="1" max="200" step="1" inputmode="numeric" value="' + esc(String(autoUi.inputs.maxChangedFiles)) + '"' + (busy ? ' disabled' : '') + '></div></div>';
      h += '<label class="auto-check-line" for="auto-run-commands"><input type="checkbox" id="auto-run-commands" data-focus-key="auto:runCommands"' + (autoUi.inputs.runCommands ? ' checked' : '') + (busy ? ' disabled' : '') + '><span>显式把 <code>runCommands</code> 转发给 rewrite（运行 quality.yaml 的命令 gate；<b>默认关</b>，仅勾选才发送 <code>runCommands:true</code>）</span></label>';
      h += '<div class="auto-hint">默认值：maxAttempts 2、maxTotalSeconds 900、maxChangedFiles 20；修改后仍受后端上限校验。高级限制折叠不影响发送的 limits 数值（summary 实时显示当前值）。</div></div></details>';
      var canApprove = applied && !busy;
      h += '<div class="auto-approve-box' + (canApprove ? '' : ' is-locked') + '"><label class="auto-approve-label" for="auto-approve"><input type="checkbox" id="auto-approve" data-focus-key="auto:approve"' + (autoUi.approvalChecked ? ' checked' : '') + (canApprove ? '' : ' disabled') + '><span>我已审阅此草稿 hash <code class="auto-approve-hash">' + esc(String(d.hash || '')) + '</code> 并批准在隔离副本中运行</span></label>' + (applied ? '' : '<div class="auto-approve-locked-hint">' + icon('lock') + '<span>需先保存并 apply 当前 hash；旧 hash 的批准不会被接受。</span></div>') + '</div>';
      h += '<div class="auto-run-row"><button type="button" id="auto-run" class="btn btn-sm auto-btn-run" data-action="auto-run" data-focus-key="auto:run" aria-describedby="auto-run-reason" title="' + esc(autoRunReasonText()) + '"' + (autoRunReady() ? '' : ' disabled') + '>' + icon('bolt') + '<span>' + (autoUi.running ? '运行中…' : '批准并运行 auto-rewrite') + '</span></button><span id="auto-run-reason" class="auto-run-reason" role="status" aria-live="polite">' + esc(autoRunReasonText()) + '</span></div>';
      if (autoUi.running) h += '<div class="auto-running" role="status" aria-live="polite"><span class="auto-spinner" aria-hidden="true"></span><span>运行中：仅本地隔离 workspace；完成后将展示 exitCode / runId / summary，并自动刷新 evidence + runs、选中新 run。不会写回源项目。</span></div>';
      if (autoUi.runError) h += '<div class="auto-error auto-run-error" role="alert" aria-live="assertive">' + icon('warning-fill') + '<div><b>运行未启动 / 未成功</b><span class="auto-error-msg">' + esc(autoUi.runError) + '</span><span class="auto-error-hint">已保留输入、草稿、保存与 apply 记录；批准勾选已移除（重试需重新勾选）。400/409 未启动 agent 或未建 run；若为 stale / hash mismatch，请重新预览、保存并 apply。若网络错误，先确认服务端是否已开始运行再重试。</span></div></div>';
      h += '</div>'; // auto-approve-form
      if (autoUi.runWarning) h += '<div class="auto-warn auto-run-warning" role="alert" aria-live="assertive">' + icon('warning-fill') + '<div><b>结果已返回，但自动刷新有缺口</b><span class="auto-error-msg">' + esc(autoUi.runWarning) + '</span></div></div>';
      if (autoUi.runResult) {
        var rr = autoUi.runResult, run = (rr.run && typeof rr.run === 'object') ? rr.run : {};
        var okExit = rr.exitCode === 0;
        h += '<div class="auto-result' + (okExit ? ' is-pass' : ' is-fail') + '" id="auto-run-result" data-auto-run-id="' + esc(String(rr.runId || '')) + '" data-auto-exit="' + esc(String(rr.exitCode)) + '" role="region" aria-label="auto-rewrite 运行结果">';
        h += '<div class="auto-result-head"><span class="auto-result-exit">exitCode ' + esc(String(rr.exitCode)) + '</span><code class="auto-run-id">' + esc(String(rr.runId || '')) + '</code><span class="auto-result-status">' + esc(String(run.status || '')) + (run.finalVerdict ? ' · ' + esc(String(run.finalVerdict)) : '') + '</span></div>';
        var facts = [];
        if (run.mode) facts.push('mode ' + run.mode + (run.mode === 'isolated' ? '（隔离副本）' : ''));
        if (run.finalBlocking != null) facts.push('finalBlocking ' + run.finalBlocking);
        if (run.finalVerdict) facts.push('finalVerdict ' + run.finalVerdict);
        if (run.stopReason) facts.push('stopReason ' + run.stopReason);
        if (Array.isArray(run.changedFiles)) facts.push('changedFiles [' + run.changedFiles.join(', ') + ']');
        if (Array.isArray(run.attempts)) facts.push('attempts ' + run.attempts.length);
        if (run.runCommands != null) facts.push('runCommands ' + String(run.runCommands));
        if (facts.length) h += '<div class="auto-result-facts">' + facts.map(function (f) { return '<span>' + esc(f) + '</span>'; }).join('') + '</div>';
        h += '<details class="auto-summary"><summary>summary（' + String(rr.summary || '').length + ' 字符，点击展开）</summary><pre class="auto-summary-pre" tabindex="0">' + esc(String(rr.summary || '（无 summary）')) + '</pre></details>';
        h += '<div class="auto-result-note">结果来自 /api/auto/rewrite 响应；已自动 loadEvidence + loadRuns 并尝试选中新 run。修复只在隔离 workspace，<b>不写回源项目</b>；需人工审阅后手动应用（C 不做自动合并/提交）。</div></div>';
      }
      h += '<details class="auto-more auto-footnote-details" id="auto-footnote-details"><summary><span class="auto-more-title">边界与说明</span><span class="auto-more-hint">非签名 · 非自动合并 · 非 CI · 点击展开</span></summary><div class="auto-footnote">' + icon('info') + '<span>边界：不是 LLM 自动修；不是自动合并 / git commit；不是 CI 工具。批准是对<b>当下草稿 hash + 当前 evidence</b> 的本地确认，非签名/身份认证；同 hash & 同 evidence 可再次运行（每次新 run）。stale 时旧批准由后端拒绝；UI 自动重读预览后旧 saved/applied 不再视为当前。</span></div></details>';
      h += '</div></section>';
      h += '</div>'; // auto-draft
    }
    h += '</section>';
    return h;
  }
  async function autoPreview(opts) {
    opts = opts || {};
    if (state.connection !== 'api' || !state.evidence || !D) { autoOnEvidenceUnavailable(); return false; }
    if (autoUi.running || autoUi.savingDraft || autoUi.applying) return false;
    var evRef = state.evidence, ep = autoUi.epoch, seq = ++autoUi.seq;
    autoUi.loading = true; autoUi.previewError = ''; autoUi.approvalChecked = false;
    renderInspector();
    try {
      var res = await fetch('/api/auto/draft', { method: 'POST', headers: { 'Content-Type': 'application/json', Accept: 'application/json' }, body: JSON.stringify({ write: false }) });
      var data = null; try { data = await res.json(); } catch (e) { data = null; }
      if (seq !== autoUi.seq || ep !== autoUi.epoch || state.evidence !== evRef) return false;
      if (!res.ok) throw new Error((data && data.error) ? String(data.error) : ('HTTP ' + res.status + (res.statusText ? ' ' + res.statusText : '')));
      var d = data && data.draft;
      if (!d || typeof d !== 'object' || typeof d.id !== 'string' || !d.id || typeof d.hash !== 'string' || !d.hash || typeof d.prompt !== 'string' || !Array.isArray(d.scope) || typeof d.evidenceHash !== 'string' || !d.evidenceHash) throw new Error('响应不符合 /api/auto/draft（需要 draft.id/hash/prompt/scope/evidenceHash）');
      autoApplyPreviewDraft(d);
      renderInspector();
      return true;
    } catch (err) {
      if (seq !== autoUi.seq || ep !== autoUi.epoch) return false;
      autoUi.loading = false; autoUi.draft = null; autoUi.previewError = (err && err.message) ? err.message : String(err);
      autoUi.savedHash = ''; autoUi.savedId = ''; autoUi.applied = null; autoUi.approvalChecked = false; autoUi.actionError = ''; autoUi.actionKind = ''; autoUi.runError = ''; autoUi.openStep = 1;
      renderInspector();
      return false;
    }
  }
  function autoApplyPreviewDraft(d) {
    var old = autoUi.draft;
    var same = !!(old && old.id === d.id && old.hash === d.hash);
    autoUi.draft = d; autoUi.previewError = ''; autoUi.loading = false;
    if (!same) { autoUi.savedHash = ''; autoUi.savedId = ''; autoUi.applied = null; autoUi.runWarning = ''; autoUi.openStep = 1; }
    if (autoUi.savedHash && (autoUi.savedHash !== d.hash || autoUi.savedId !== d.id)) { autoUi.savedHash = ''; autoUi.savedId = ''; }
    if (autoUi.applied && (autoUi.applied.id !== d.id || autoUi.applied.hash !== d.hash || autoUi.applied.evidenceHash !== d.evidenceHash)) autoUi.applied = null;
    autoUi.approvalChecked = false; autoUi.actionError = ''; autoUi.actionKind = ''; autoUi.runError = '';
  }
  async function autoSaveDraft() {
    if (autoIsBusy() || !autoUi.draft) return false;
    var d = autoUi.draft, ep = autoUi.epoch;
    autoUi.savingDraft = true; autoUi.actionError = ''; autoUi.actionKind = ''; autoUi.approvalChecked = false;
    renderInspector();
    try {
      var res = await fetch('/api/auto/draft', { method: 'POST', headers: { 'Content-Type': 'application/json', Accept: 'application/json' }, body: JSON.stringify({ id: d.id, write: true }) });
      var data = null; try { data = await res.json(); } catch (e) { data = null; }
      if (ep !== autoUi.epoch) return false;
      if (!res.ok) throw new Error((data && data.error) ? String(data.error) : ('HTTP ' + res.status + (res.statusText ? ' ' + res.statusText : '')));
      if (!data || data.written !== true || !data.draft || typeof data.draft.id !== 'string' || typeof data.draft.hash !== 'string' || typeof data.draft.prompt !== 'string' || !Array.isArray(data.draft.scope) || typeof data.draft.evidenceHash !== 'string') throw new Error('响应不符合 /api/auto/draft write:true（需要 draft + written:true）');
      autoUi.savingDraft = false;
      var returned = data.draft;
      autoApplyPreviewDraft(returned);
      autoUi.savedHash = returned.hash; autoUi.savedId = returned.id; autoUi.approvalChecked = false;
      autoUi.openStep = 2; // task-45: saved → auto switch to Step 2 (保存并应用)
      renderInspector();
      var changed = !(d.id === returned.id && d.hash === returned.hash);
      showToast('草稿已保存：' + returned.id + '（仅 .autoatlas/auto/prompts；' + (changed ? '证据已变化，预览已更新；' : '') + '未改 active，未运行 agent）', 'success');
      return true;
    } catch (err) {
      if (ep !== autoUi.epoch) return false;
      autoUi.savingDraft = false; autoUi.actionKind = 'save'; autoUi.actionError = (err && err.message) ? err.message : String(err);
      renderInspector();
      return false;
    }
  }
  async function autoApplyDraft() {
    if (autoIsBusy() || !autoUi.draft) return false;
    if (!autoDraftIsSaved()) { autoUi.actionKind = 'apply'; autoUi.actionError = '请先保存当前草稿到 .autoatlas/auto/prompts，再 apply（不会自动 apply）。'; renderInspector(); return false; }
    var d = autoUi.draft, ep = autoUi.epoch;
    autoUi.applying = true; autoUi.actionError = ''; autoUi.actionKind = ''; autoUi.approvalChecked = false;
    renderInspector();
    try {
      var res = await fetch('/api/auto/apply', { method: 'POST', headers: { 'Content-Type': 'application/json', Accept: 'application/json' }, body: JSON.stringify({ id: d.id, hash: d.hash }) });
      var data = null; try { data = await res.json(); } catch (e) { data = null; }
      if (ep !== autoUi.epoch) return false;
      if (!res.ok) throw new Error((data && data.error) ? String(data.error) : ('HTTP ' + res.status + (res.statusText ? ' ' + res.statusText : '')));
      if (!data || typeof data !== 'object' || data.kind !== 'autoatlas.auto_prompt_applied' || data.id !== d.id || data.hash !== d.hash || typeof data.appliedAt !== 'string' || typeof data.activePrompt !== 'string') throw new Error('响应不符合 /api/auto/apply（需要 AppliedRecord：kind/id/hash/appliedAt/activePrompt）');
      autoUi.applying = false;
      if (!(autoUi.draft && autoUi.draft.id === d.id && autoUi.draft.hash === d.hash)) {
        autoUi.actionKind = 'apply'; autoUi.actionError = 'apply 已完成，但证据/预览已变化（当前预览 hash 与已 apply 的不同）；请重新保存并 apply 当前草稿。'; autoUi.approvalChecked = false; renderInspector(); return false;
      }
      autoUi.applied = data; autoUi.actionError = ''; autoUi.actionKind = ''; autoUi.approvalChecked = false;
      autoUi.openStep = 3; // task-45: applied → auto switch to Step 3 (批准并运行)
      renderInspector();
      showToast('已应用草稿：active prompt = ' + data.activePrompt + '（未运行 agent）', 'success');
      return true;
    } catch (err) {
      if (ep !== autoUi.epoch) return false;
      autoUi.applying = false; autoUi.actionKind = 'apply'; autoUi.actionError = (err && err.message) ? err.message : String(err);
      renderInspector();
      return false;
    }
  }
  async function autoRunRewrite() {
    if (!autoRunReady()) return false;
    var ep = autoUi.epoch, d = autoUi.draft, lim = autoRunLimits();
    var payload = { approve: d.id + ':' + d.hash, maxAttempts: lim.maxAttempts, maxTotalSeconds: lim.maxTotalSeconds, maxChangedFiles: lim.maxChangedFiles };
    var cmd = String(autoUi.inputs.agentCmd == null ? '' : autoUi.inputs.agentCmd).trim();
    if (cmd) payload.agentCmd = cmd;
    if (autoUi.inputs.runCommands === true) payload.runCommands = true;
    autoUi.running = true; autoUi.runError = ''; autoUi.runWarning = ''; autoUi.runResult = null; autoUi.approvalChecked = false; autoUi.openStep = 3;
    renderInspector();
    try {
      var res = await fetch('/api/auto/rewrite', { method: 'POST', headers: { 'Content-Type': 'application/json', Accept: 'application/json' }, body: JSON.stringify(payload) });
      var data = null; try { data = await res.json(); } catch (e) { data = null; }
      if (ep !== autoUi.epoch) return false;
      if (!res.ok) throw new Error((data && data.error) ? String(data.error) : ('HTTP ' + res.status + (res.statusText ? ' ' + res.statusText : '')));
      if (!data || data.completed !== true || typeof data.exitCode !== 'number' || typeof data.runId !== 'string' || !data.runId || !data.run || typeof data.run !== 'object') throw new Error('响应不符合 /api/auto/rewrite（需要 {completed:true, exitCode, runId, run, summary}）');
      autoUi.running = false;
      autoUi.runResult = { completed: true, exitCode: data.exitCode, runId: data.runId, run: data.run, summary: typeof data.summary === 'string' ? data.summary : '' };
      autoUi.approvalChecked = false; autoUi.openStep = 3;
      renderInspector();
      showToast('auto-rewrite 完成：run ' + data.runId + '（exitCode ' + data.exitCode + '）', data.exitCode === 0 ? 'success' : 'warn');
      var runsOk = await loadRuns({ silent: false });
      if (ep !== autoUi.epoch) return true;
      var evOk = await loadEvidence({ run: data.runId, clear: true });
      if (ep !== autoUi.epoch) return true;
      if (!runsOk || !evOk) {
        var bits = [];
        if (!runsOk) bits.push('runs 未更新（' + (state.runsError || '加载失败') + '）');
        if (!evOk) bits.push('新 run 证据未加载（' + (state.evidenceError || '加载失败') + '）');
        autoUi.runWarning = '运行已完成，但自动刷新未完全成功 — ' + bits.join('；') + '。可稍后点证据刷新或重选 run；运行结果不会丢失。';
        renderInspector();
      }
      return true;
    } catch (err) {
      if (ep !== autoUi.epoch) return false;
      autoUi.running = false; autoUi.runError = (err && err.message) ? err.message : String(err); autoUi.approvalChecked = false; autoUi.openStep = 3;
      renderInspector();
      return false;
    }
  }

  function toggleEvidenceKey(key) { if (!key) return; if (evidenceUi.expanded.has(key)) evidenceUi.expanded.delete(key); else evidenceUi.expanded.add(key); }
  function revealModuleForFile(path) {
    var f = D && D.fileByPath.get(path);
    if (!f) return;
    selectModule(f.module, { expand: true, activeFile: path, leftActive: 'architecture' });
  }

  // ── quick open (Ctrl+P) ──────────────────────────────────────────────────────
  var quickOpenOpen = false;
  var quickOpenSel = 0;
  var quickOpenItems = [];
  var quickOpenReturnFocus = null;
  function quickOpenResults(query) {
    var q = String(query || '').trim().toLowerCase();
    var items = [];
    D.files.forEach(function (f) {
      var full = f.path.toLowerCase(), base = basename(f.path).toLowerCase();
      var score = -1, bi = -1, pi = -1;
      if (!q) score = 0;
      else {
        bi = base.indexOf(q);
        pi = full.indexOf(q);
        if (bi === 0) score = 400 - base.length;
        else if (bi > 0) score = 300 - bi;
        else if (pi >= 0) score = 200 - pi;
        else {
          var qi = 0;
          for (var i = 0; i < base.length && qi < q.length; i += 1) { if (base[i] === q[qi]) qi += 1; }
          if (qi === q.length) score = 50;
        }
      }
      if (score >= 0) items.push({ f: f, score: score, base: basename(f.path), dir: dirname(f.path) });
    });
    items.sort(function (a, b) { return b.score - a.score || byString(a.f.path, b.f.path); });
    return items;
  }
  function markMatch(text, q) {
    var s = String(text || '');
    if (!q) return esc(s);
    var i = s.toLowerCase().indexOf(q);
    if (i < 0) return esc(s);
    return esc(s.slice(0, i)) + '<mark>' + esc(s.slice(i, i + q.length)) + '</mark>' + esc(s.slice(i + q.length));
  }
  function setQuickOpenSel(i) {
    if (!quickOpenItems.length) { quickOpenSel = 0; return; }
    quickOpenSel = (i + quickOpenItems.length) % quickOpenItems.length;
    var rows = $$('#quick-open-list .qo-row');
    rows.forEach(function (r, idx) {
      r.classList.toggle('is-selected', idx === quickOpenSel);
      r.setAttribute('aria-selected', String(idx === quickOpenSel));
    });
    var sel = rows[quickOpenSel];
    if (sel && sel.scrollIntoView) sel.scrollIntoView({ block: 'nearest' });
    var input = $('#quick-open-input');
    if (input) input.setAttribute('aria-activedescendant', 'qo-opt-' + quickOpenSel);
  }
  function renderQuickOpenList() {
    var list = $('#quick-open-list');
    if (!list || !D) return;
    var input = $('#quick-open-input');
    var raw = input ? input.value.trim() : '';
    var q = raw.toLowerCase();
    quickOpenItems = quickOpenResults(raw);
    if (quickOpenSel >= quickOpenItems.length) quickOpenSel = Math.max(0, quickOpenItems.length - 1);
    var cnt = $('#quick-open-count');
    if (cnt) cnt.textContent = quickOpenItems.length + ' / ' + D.files.length + ' files';
    if (!quickOpenItems.length) {
      list.innerHTML = '<div class="qo-empty">没有匹配 “' + esc(raw) + '” 的文件<br>试试文件名或路径的一部分</div>';
      if (input) input.removeAttribute('aria-activedescendant');
      return;
    }
    list.innerHTML = quickOpenItems.map(function (it, i) {
      var k = langKind(it.f.language || '');
      var baseHas = it.base.toLowerCase().indexOf(q) !== -1;
      return '<button type="button" role="option" id="qo-opt-' + i + '" aria-selected="' + (i === quickOpenSel) + '" class="qo-row' + (i === quickOpenSel ? ' is-selected' : '') + '" data-qo-index="' + i + '" title="' + esc(it.f.path) + '">' +
        '<span class="file-ico ' + LANG_META[k].fclass + '">' + icon('file') + '</span>' +
        '<span class="qo-base">' + (baseHas ? markMatch(it.base, q) : esc(it.base)) + '</span>' +
        '<span class="qo-dir">' + (baseHas ? esc(it.dir) : markMatch(it.dir, q)) + '</span>' +
        '<span class="qo-lang">' + esc(LANG_META[k].short) + '</span></button>';
    }).join('');
    var sel = list.querySelector('.qo-row.is-selected');
    if (sel && sel.scrollIntoView) sel.scrollIntoView({ block: 'nearest' });
    if (input) input.setAttribute('aria-activedescendant', 'qo-opt-' + quickOpenSel);
  }
  function openQuickOpen() {
    if (!D) return;
    closePopups(); hideEdgeTip(); leaveEdge();
    var layer = $('#quick-open');
    if (!layer) return;
    quickOpenReturnFocus = document.activeElement;
    layer.hidden = false;
    quickOpenOpen = true;
    quickOpenSel = 0;
    var input = $('#quick-open-input');
    if (input) input.value = '';
    renderQuickOpenList();
    var qoPanel = layer.querySelector('.qo-panel');
    applyFloatOffset(qoPanel, 'quick-open');
    requestAnimationFrame(function () { if (!layer.hidden && qoPanel) clampFloatOffset(qoPanel, 'quick-open'); });
    setTimeout(function () { try { input.focus(); input.select(); } catch (e) {} }, 20);
  }
  function closeQuickOpen(restoreFocus) {
    var layer = $('#quick-open');
    if (!layer || layer.hidden) { quickOpenOpen = false; return; }
    layer.hidden = true;
    quickOpenOpen = false;
    var input = $('#quick-open-input');
    if (input && document.activeElement === input) { try { input.blur(); } catch (e) {} }
    if (restoreFocus !== false && quickOpenReturnFocus && typeof quickOpenReturnFocus.focus === 'function' && document.contains(quickOpenReturnFocus)) {
      try { quickOpenReturnFocus.focus({ preventScroll: true }); } catch (e) {}
    }
    quickOpenReturnFocus = null;
  }
  function moveQuickSel(delta) { if (quickOpenItems.length) setQuickOpenSel(quickOpenSel + delta); }
  function chooseQuickIndex(i) {
    var it = quickOpenItems[i];
    if (!it) return;
    var p = it.f.path;
    closeQuickOpen(false);
    openFileTab(p);
  }

  // ── desktop window chrome (Tauri v2 global API) ──────────────────────────────
  var tauriWindow = null;
  var tauriJsDrag = false;
  var tauriDblHandledAt = 0;
  var allowWindowClose = false;
  function getTauriWindow() {
    try {
      var t = window.__TAURI__;
      var tw = t && t.window;
      if (tw && typeof tw.getCurrentWindow === 'function') {
        var w = tw.getCurrentWindow();
        if (w) return w;
      }
    } catch (e) {}
    return null;
  }
  function updateMaxButton(max) {
    var btn = $('#win-max');
    var m = !!max;
    tauriIsMaximized = m;
    if (!btn) return;
    btn.innerHTML = icon(m ? 'restore' : 'square');
    btn.setAttribute('aria-label', m ? '还原窗口' : '最大化窗口');
    btn.title = m ? '还原' : '最大化';
    btn.dataset.maximized = m ? '1' : '0';
  }
  function refreshWindowMaxState() {
    if (!tauriWindow || typeof tauriWindow.isMaximized !== 'function') return Promise.resolve(false);
    return Promise.resolve().then(function () { return tauriWindow.isMaximized(); }).then(function (m) { updateMaxButton(m); return m; }).catch(function () { return false; });
  }
  function toggleWindowMaximize() {
    if (!tauriWindow || typeof tauriWindow.toggleMaximize !== 'function') return;
    var p;
    try { p = tauriWindow.toggleMaximize(); } catch (e) { showToast('窗口操作失败：' + (e && e.message ? e.message : e), 'error'); return; }
    Promise.resolve(p).then(function () { return refreshWindowMaxState(); }).catch(function (err) { showToast('窗口操作失败：' + (err && err.message ? err.message : err), 'error'); });
  }
  function minimizeTauriWindow() {
    if (!tauriWindow || typeof tauriWindow.minimize !== 'function') return;
    try {
      Promise.resolve(tauriWindow.minimize()).catch(function (err) { showToast('最小化失败：' + (err && err.message ? err.message : err), 'error'); });
    } catch (e) { showToast('最小化失败：' + (e && e.message ? e.message : e), 'error'); }
  }
  function closeTauriWindow() {
    if (!tauriWindow || typeof tauriWindow.close !== 'function') return;
    var dirty = dirtyFileCount();
    if (dirty > 0) {
      var ok = true;
      try { ok = window.confirm('有 ' + dirty + ' 个文件尚未保存。仍要关闭窗口吗？未保存的更改将丢失。'); } catch (e) { ok = true; }
      if (!ok) return;
    }
    allowWindowClose = true;
    try {
      Promise.resolve(tauriWindow.close()).catch(function (err) {
        allowWindowClose = false;
        showToast('关闭窗口失败：' + (err && err.message ? err.message : err), 'error');
      });
    } catch (e) { allowWindowClose = false; }
  }
  function initDesktopWindow() {
    if (tauriWindow) return;
    var w = getTauriWindow();
    if (!w) return;
    tauriWindow = w;
    document.documentElement.classList.add('is-desktop');
    var tb = $('#titlebar');
    tauriJsDrag = !!tb && typeof w.startDragging === 'function';
    // Tauri v2 injects its own data-tauri-drag-region handler (it also toggles maximize on double click).
    // When the JS Window API works (our primary path) remove the declarative fallback to avoid double handling;
    // when startDragging is missing, leave the attribute in place as the fallback drag region.
    if (tb && tauriJsDrag) tb.removeAttribute('data-tauri-drag-region');
    refreshWindowMaxState();
  }
  function bindNewUi() {
    // quick open
    var qb = $('#btn-quick-open');
    if (qb) qb.addEventListener('click', openQuickOpen);
    var qLayer = $('#quick-open');
    if (qLayer) {
      qLayer.addEventListener('mousedown', function (e) { if (e.target === qLayer) { e.preventDefault(); closeQuickOpen(); } });
      var qInput = $('#quick-open-input');
      if (qInput) qInput.addEventListener('input', function () { quickOpenSel = 0; renderQuickOpenList(); });
      var qList = $('#quick-open-list');
      if (qList) {
        qList.addEventListener('click', function (e) {
          var row = e.target.closest('.qo-row');
          if (row) chooseQuickIndex(Number(row.dataset.qoIndex));
        });
        qList.addEventListener('mousemove', function (e) {
          var row = e.target.closest('.qo-row');
          if (!row) return;
          var i = Number(row.dataset.qoIndex);
          if (i !== quickOpenSel) setQuickOpenSel(i);
        });
      }
    }
    // unsaved-changes dialog
    var dlg = $('#dlg-unsaved');
    if (dlg) {
      dlg.addEventListener('close', function () { pendingClosePath = null; });
      var discard = $('#unsaved-discard');
      if (discard) discard.addEventListener('click', function () {
        var p = pendingClosePath;
        if (dlg.open) dlg.close();
        if (p) closeFileTabNow(p);
      });
      var saveBtn = $('#unsaved-save');
      if (saveBtn) saveBtn.addEventListener('click', function () {
        var p = pendingClosePath;
        if (!p) { if (dlg.open) dlg.close(); return; }
        var old = saveBtn.textContent;
        saveBtn.disabled = true;
        saveBtn.textContent = '保存中…';
        saveFileDoc(p).then(function (ok) {
          saveBtn.disabled = false;
          saveBtn.textContent = old;
          if (dlg.open) dlg.close();
          if (ok) closeFileTabNow(p);
        });
      });
    }
    // window controls (hidden in browser mode; only callable once Tauri global API is detected)
    var wmin = $('#win-min'), wmax = $('#win-max'), wclose = $('#win-close');
    if (wmin) wmin.addEventListener('click', minimizeTauriWindow);
    if (wmax) wmax.addEventListener('click', toggleWindowMaximize);
    if (wclose) wclose.addEventListener('click', closeTauriWindow);
    var titlebar = $('#titlebar');
    if (titlebar) {
      var NON_DRAG = 'button, a, input, textarea, select, label, summary, [contenteditable="true"], [role="button"], [role="tab"], [role="menuitem"], [aria-haspopup="true"], .project-widget, .menu-trigger, #win-controls';
      var isBlank = function (e) {
        if (!titlebar.contains(e.target)) return false;
        if (e.target.closest && e.target.closest(NON_DRAG)) return false;
        return true;
      };
      titlebar.addEventListener('mousedown', function (e) {
        if (!tauriWindow || !tauriJsDrag) return;
        if (e.button !== 0 || !isBlank(e)) return;
        if (e.detail === 2) {
          e.preventDefault();
          tauriDblHandledAt = Date.now();
          toggleWindowMaximize();
          return;
        }
        if (e.detail > 2) return;
        e.preventDefault();
        try {
          var r = tauriWindow.startDragging();
          if (r && typeof r.catch === 'function') r.catch(function (err) { console.warn('startDragging failed', err); });
        } catch (err) { console.warn('startDragging failed', err); }
      });
      titlebar.addEventListener('dblclick', function (e) {
        if (!tauriWindow || !tauriJsDrag) return;
        if (!isBlank(e)) return;
        if (Date.now() - tauriDblHandledAt < 120) { tauriDblHandledAt = 0; return; }
        e.preventDefault();
        toggleWindowMaximize();
      });
      var maxTimer = null;
      window.addEventListener('resize', function () {
        if (!tauriWindow) return;
        clearTimeout(maxTimer);
        maxTimer = setTimeout(function () { refreshWindowMaxState(); }, 180);
      });
    }
    window.addEventListener('beforeunload', function (e) {
      if (allowWindowClose) return;
      if (dirtyFileCount() > 0) {
        e.preventDefault();
        e.returnValue = '';
        return '';
      }
    });
    bindPanelResizers();
    bindFloating();
    bindRewriteUi();
    bindFileReliabilityUi();
    bindFindUi();
    bindEvidenceUi();
  }

  // ── task-10: menu actions, resizable tool windows, floating window dragging ──
  var STUDIO_VERSION = '0.3.0';
  var LS_PANELS = 'autoatlas-studio:panel-widths';
  var LS_TREE = 'autoatlas-studio:tree-expanded';
  var panelWidths = { project: null, right: null };
  var panelDrag = null;
  var tauriIsMaximized = false;

  function panelDefaultWidth(side) {
    var wide = (window.innerWidth || 1280) >= 1500;
    if (side === 'project') return wide ? 214 : 200;
    return wide ? 308 : 296;
  }
  function panelLimits(side) {
    var vw = window.innerWidth || document.documentElement.clientWidth || 1280;
    var rails = 68, minEditor = 300;
    if (side === 'project') {
      var rp = $('#right-panel');
      var rightW = state.rightOpen ? ((rp && rp.getBoundingClientRect().width) || panelDefaultWidth('right')) : 0;
      return { min: 168, max: Math.max(168, Math.min(430, Math.round(vw - rails - rightW - minEditor))) };
    }
    var pp = $('#project-panel');
    var leftW = state.projectOpen ? ((pp && pp.getBoundingClientRect().width) || panelDefaultWidth('project')) : 0;
    return { min: 236, max: Math.max(236, Math.min(480, Math.round(vw - rails - leftW - minEditor))) };
  }
  function loadPanelWidths() {
    panelWidths = { project: null, right: null };
    try {
      var raw = localStorage.getItem(LS_PANELS);
      if (raw) {
        var o = JSON.parse(raw);
        if (o && typeof o === 'object') {
          if (Number.isFinite(Number(o.project)) && Number(o.project) > 0) panelWidths.project = Number(o.project);
          if (Number.isFinite(Number(o.right)) && Number(o.right) > 0) panelWidths.right = Number(o.right);
        }
      }
    } catch (e) {}
  }
  function persistPanelWidths() {
    try {
      var o = {};
      if (panelWidths.project != null) o.project = Math.round(panelWidths.project);
      if (panelWidths.right != null) o.right = Math.round(panelWidths.right);
      if (Object.keys(o).length) localStorage.setItem(LS_PANELS, JSON.stringify(o));
      else localStorage.removeItem(LS_PANELS);
    } catch (e) {}
  }
  function setPanelWidth(side, width) {
    var app = $('#app');
    if (!app) return;
    var lim = panelLimits(side);
    var w = clamp(Math.round(width), lim.min, lim.max);
    panelWidths[side] = w;
    app.style.setProperty(side === 'project' ? '--project-w' : '--inspector-w', w + 'px');
    var res = $(side === 'project' ? '#resizer-left' : '#resizer-right');
    if (res) {
      res.setAttribute('aria-valuemin', String(lim.min));
      res.setAttribute('aria-valuemax', String(lim.max));
      res.setAttribute('aria-valuenow', String(w));
    }
  }
  function applyPanelWidths() {
    var app = $('#app');
    if (!app) return;
    ['project', 'right'].forEach(function (side) {
      var key = side === 'project' ? '--project-w' : '--inspector-w';
      var res = $(side === 'project' ? '#resizer-left' : '#resizer-right');
      var el = $(side === 'project' ? '#project-panel' : '#right-panel');
      if (panelWidths[side] == null) {
        app.style.removeProperty(key); // fall back to the :root / @media defaults
        if (res && el) {
          var lim = panelLimits(side);
          var w = Math.round(el.getBoundingClientRect().width) || panelDefaultWidth(side);
          res.setAttribute('aria-valuemin', String(lim.min));
          res.setAttribute('aria-valuemax', String(lim.max));
          res.setAttribute('aria-valuenow', String(w));
        }
      } else {
        setPanelWidth(side, panelWidths[side]);
      }
    });
  }
  function resetPanelWidths(side) {
    if (side === 'project' || side === 'right') panelWidths[side] = null;
    else { panelWidths.project = null; panelWidths.right = null; }
    persistPanelWidths();
    applyPanelWidths();
    scheduleEdges();
    var msg;
    if (side === 'project') msg = '已重置 Project 宽度为默认值（' + Math.round($('#project-panel').getBoundingClientRect().width) + 'px）';
    else if (side === 'right') msg = '已重置右侧栏宽度为默认值（' + Math.round($('#right-panel').getBoundingClientRect().width) + 'px）';
    else msg = '已重置左右面板宽度为默认值';
    showToast(msg, 'info');
  }
  function bindPanelResizers() {
    [['#resizer-left', 'project'], ['#resizer-right', 'right']].forEach(function (pair) {
      var handle = $(pair[0]), side = pair[1];
      if (!handle) return;
      handle.addEventListener('pointerdown', function (e) {
        if (e.button !== undefined && e.button !== 0) return;
        e.preventDefault();
        var panel = $(side === 'project' ? '#project-panel' : '#right-panel');
        if (!panel) return;
        panelDrag = { side: side, pointerId: e.pointerId, startX: e.clientX, startW: panel.getBoundingClientRect().width, handle: handle };
        try { handle.setPointerCapture(e.pointerId); } catch (err) {}
        handle.classList.add('is-dragging');
        document.body.classList.add('is-resizing-panels');
        document.body.style.cursor = 'col-resize';
        try { handle.focus({ preventScroll: true }); } catch (err) {}
      });
      handle.addEventListener('pointermove', function (e) {
        if (!panelDrag || panelDrag.handle !== handle || panelDrag.pointerId !== e.pointerId) return;
        var dx = e.clientX - panelDrag.startX;
        var raw = side === 'project' ? panelDrag.startW + dx : panelDrag.startW - dx;
        setPanelWidth(side, raw);
        scheduleEdges();
      });
      var end = function (e) {
        if (!panelDrag || panelDrag.handle !== handle) return;
        if (e && e.pointerId !== undefined && e.pointerId !== panelDrag.pointerId) return;
        panelDrag = null;
        handle.classList.remove('is-dragging');
        document.body.classList.remove('is-resizing-panels');
        document.body.style.cursor = '';
        try { handle.releasePointerCapture(e.pointerId); } catch (err) {}
        persistPanelWidths();
        scheduleEdges();
      };
      handle.addEventListener('pointerup', end);
      handle.addEventListener('pointercancel', end);
      handle.addEventListener('lostpointercapture', end);
      handle.addEventListener('dblclick', function (e) { e.preventDefault(); resetPanelWidths(side); });
      handle.addEventListener('keydown', function (e) {
        var k = e.key;
        if (k !== 'ArrowLeft' && k !== 'ArrowRight' && k !== 'Home' && k !== 'End') return;
        e.preventDefault();
        var panel = $(side === 'project' ? '#project-panel' : '#right-panel');
        var cur = panel.getBoundingClientRect().width;
        var lim = panelLimits(side);
        var step = e.shiftKey ? 40 : 12;
        var next;
        if (k === 'Home') next = lim.min;
        else if (k === 'End') next = lim.max;
        else {
          var dir = k === 'ArrowRight' ? 1 : -1;
          if (side === 'right') dir = -dir; // the right handle widens its panel when moved left
          next = cur + dir * step;
        }
        setPanelWidth(side, next);
        persistPanelWidths();
        scheduleEdges();
      });
    });
  }

  // tree expansion persistence (optional localStorage memory; '' root is always kept)
  function loadTreeExpanded() {
    try {
      var raw = localStorage.getItem(LS_TREE);
      if (!raw) return null;
      var arr = JSON.parse(raw);
      if (Array.isArray(arr)) {
        var s = new Set(['']);
        arr.forEach(function (p) { if (typeof p === 'string') s.add(p); });
        return s;
      }
    } catch (e) {}
    return null;
  }
  function persistTreeExpanded() {
    try {
      var arr = [];
      state.treeExpanded.forEach(function (p) { if (p) arr.push(p); });
      localStorage.setItem(LS_TREE, JSON.stringify(arr));
    } catch (e) {}
  }
  function allTreeDirPaths() {
    var s = new Set(['']);
    function walk(node) {
      if (!node || node.type !== 'dir') return;
      s.add(node.path);
      (node.children || []).forEach(walk);
    }
    if (D && D.tree) walk(D.tree);
    return s;
  }
  function expandAllTree() {
    if (!D) return;
    state.leftActive = 'project';
    state.treeExpanded = allTreeDirPaths();
    persistTreeExpanded();
    renderAll();
  }
  function ensureTreePathVisible(path) {
    var dir = dirname(path);
    if (!dir || dir === '.') return;
    var parts = dir.split('/');
    var cur = '';
    var changed = false;
    for (var i = 0; i < parts.length; i += 1) {
      cur = cur ? cur + '/' + parts[i] : parts[i];
      if (!state.treeExpanded.has(cur)) { state.treeExpanded.add(cur); changed = true; }
    }
    if (changed) persistTreeExpanded();
  }
  function showAbout() {
    var dlg = $('#dlg-about');
    if (!dlg) return;
    var set = function (id, t) { var el = $(id); if (el) el.textContent = t; };
    var eng = $('#sb-engine');
    set('#about-engine', eng ? eng.textContent.trim() : 'Atlas Engine');
    set('#about-repo', state.repo || '—');
    var connTxt = state.connection === 'api' ? '本地引擎 · GET /api/state' : '离线演示 · demo-state.js';
    set('#about-conn', connTxt);
    if (!dlg.open) dlg.showModal();
  }
  function openAboutFromMenu() { showAbout(); }

  // editor history actions (for the Edit menu); plain Ctrl+Z inside the textarea stays native
  function runEditorHistory(kind) {
    var ta = $('#file-textarea');
    if (!ta) { showToast('当前没有可编辑的文件输入框。', 'info'); return; }
    var path = state.tab.indexOf('file:') === 0 ? state.tab.slice(5) : '';
    var doc = path ? state.fileDocs.get(path) : null;
    if (!doc) return;
    try { ta.focus({ preventScroll: true }); } catch (e) { ta.focus(); }
    var ok = false;
    try { ok = document.execCommand(kind === 'redo' ? 'redo' : 'undo'); } catch (e) { ok = false; }
    if (!ok) { showToast(kind === 'redo' ? '没有可重做的编辑器输入。' : '没有可撤销的编辑器输入。', 'info'); return; }
    // Chromium fires an input event for execCommand undo/redo; sync defensively if it did not.
    if (ta.value !== doc.content) ta.dispatchEvent(new Event('input', { bubbles: true }));
  }
  function closeActiveTab() {
    if (state.tab.indexOf('file:') === 0) { requestCloseFile(state.tab.slice(5)); return; }
    if (state.tab.indexOf('prompt:') === 0) { closePromptTab(state.tab.slice(7)); return; }
    showToast('当前标签是固定视图，无法关闭；可关闭文件 / Prompt 标签。', 'info');
  }
  function toggleRightPanel() {
    state.rightOpen = !state.rightOpen;
    renderAll();
  }
  function activeFileDoc() {
    return state.tab.indexOf('file:') === 0 ? state.fileDocs.get(state.tab.slice(5)) : null;
  }

  // ── floating windows (dialogs + quick open): drag by title bar, clamp to viewport, dblclick resets ──
  var floatPos = new Map(); // key -> {x, y}; applied via the CSS `translate` property (independent of transform animations)
  var floatDrag = null;
  var FLOAT_PAD = 6;
  var FLOAT_IGNORE = 'button, a, input, textarea, select, option, label, [contenteditable="true"], [role="button"], [role="link"], .qo-esc, .no-float-drag';
  function applyFloatOffset(el, key) {
    if (!el) return;
    var o = floatPos.get(key);
    el.style.translate = (o && (o.x || o.y)) ? (o.x + 'px ' + o.y + 'px') : '';
    if (o) clampFloatOffset(el, key);
  }
  function clampFloatOffset(el, key) {
    var o = floatPos.get(key);
    if (!o || !el) return;
    var r = el.getBoundingClientRect();
    var baseLeft = r.left - o.x, baseTop = r.top - o.y;
    var minDx = FLOAT_PAD - baseLeft, maxDx = window.innerWidth - FLOAT_PAD - (baseLeft + r.width);
    if (maxDx < minDx) maxDx = minDx;
    var minDy = FLOAT_PAD - baseTop, maxDy = window.innerHeight - FLOAT_PAD - (baseTop + r.height);
    if (maxDy < minDy) maxDy = minDy;
    var nx = clamp(o.x, minDx, maxDx), ny = clamp(o.y, minDy, maxDy);
    if (nx !== o.x || ny !== o.y) {
      floatPos.set(key, { x: nx, y: ny });
      el.style.translate = nx + 'px ' + ny + 'px';
    }
  }
  function resetFloatOffset(el, key) {
    floatPos.delete(key);
    if (el) el.style.translate = '';
  }
  function resetAllFloating() {
    floatPos.clear();
    $$('dialog').forEach(function (d) { if (d.style) d.style.translate = ''; });
    var qp = $('#quick-open .qo-panel');
    if (qp) qp.style.translate = '';
    showToast('已重置所有浮窗位置（居中）', 'info');
  }
  function clampOpenFloatings() {
    $$('dialog[open]').forEach(function (d) { if (d.id && floatPos.has(d.id)) clampFloatOffset(d, d.id); });
    var layer = $('#quick-open');
    if (layer && !layer.hidden) {
      var qp = layer.querySelector('.qo-panel');
      if (qp && floatPos.has('quick-open')) clampFloatOffset(qp, 'quick-open');
    }
  }
  function bindFloatHandle(el, key, handle) {
    if (!el || !handle) return;
    handle.addEventListener('pointerdown', function (e) {
      if (e.pointerType === 'mouse' && e.button !== 0) return;
      if (e.target.closest && e.target.closest(FLOAT_IGNORE)) return;
      e.preventDefault();
      e.stopPropagation();
      var r = el.getBoundingClientRect();
      var o = floatPos.get(key) || { x: 0, y: 0 };
      floatDrag = {
        el: el, key: key, handle: handle, pointerId: e.pointerId,
        startX: e.clientX, startY: e.clientY, dx: o.x, dy: o.y,
        baseLeft: r.left - o.x, baseTop: r.top - o.y, w: r.width, h: r.height
      };
      try { handle.setPointerCapture(e.pointerId); } catch (err) {}
      handle.classList.add('is-dragging');
      el.classList.add('is-float-dragging');
      document.body.classList.add('is-float-moving');
      document.body.style.cursor = 'move';
    });
    handle.addEventListener('pointermove', function (e) {
      if (!floatDrag || floatDrag.handle !== handle || floatDrag.pointerId !== e.pointerId) return;
      var st = floatDrag;
      var minDx = FLOAT_PAD - st.baseLeft, maxDx = window.innerWidth - FLOAT_PAD - (st.baseLeft + st.w);
      if (maxDx < minDx) maxDx = minDx;
      var minDy = FLOAT_PAD - st.baseTop, maxDy = window.innerHeight - FLOAT_PAD - (st.baseTop + st.h);
      if (maxDy < minDy) maxDy = minDy;
      var nx = clamp(st.dx + e.clientX - st.startX, minDx, maxDx);
      var ny = clamp(st.dy + e.clientY - st.startY, minDy, maxDy);
      floatPos.set(st.key, { x: nx, y: ny });
      st.el.style.translate = nx + 'px ' + ny + 'px';
    });
    var end = function (e) {
      if (!floatDrag || floatDrag.handle !== handle) return;
      if (e && e.pointerId !== undefined && floatDrag.pointerId !== e.pointerId) return;
      floatDrag = null;
      handle.classList.remove('is-dragging');
      el.classList.remove('is-float-dragging');
      document.body.classList.remove('is-float-moving');
      document.body.style.cursor = '';
      try { handle.releasePointerCapture(e.pointerId); } catch (err) {}
      clampFloatOffset(el, key);
    };
    handle.addEventListener('pointerup', end);
    handle.addEventListener('pointercancel', end);
    handle.addEventListener('lostpointercapture', end);
    handle.addEventListener('dblclick', function (e) {
      if (e.target.closest && e.target.closest(FLOAT_IGNORE)) return;
      e.preventDefault();
      e.stopPropagation();
      resetFloatOffset(el, key);
    });
  }
  function bindFloating() {
    $$('dialog').forEach(function (dlg) {
      var head = dlg.querySelector('.dlg-head');
      if (!head) return;
      if (!head.title) head.title = '拖动标题栏移动窗口；双击重置居中';
      bindFloatHandle(dlg, dlg.id, head);
    });
    var qoPanel = $('#quick-open .qo-panel');
    var qoHead = $('#quick-open .qo-head');
    if (qoPanel && qoHead) bindFloatHandle(qoPanel, 'quick-open', qoHead);
    if (typeof MutationObserver !== 'undefined') {
      var mo = new MutationObserver(function (muts) {
        muts.forEach(function (m) {
          var d = m.target;
          if (m.attributeName === 'open' && d.open) {
            applyFloatOffset(d, d.id);
            requestAnimationFrame(function () { if (d.open) clampFloatOffset(d, d.id); });
          }
        });
      });
      $$('dialog').forEach(function (d) { mo.observe(d, { attributes: true, attributeFilter: ['open'] }); });
    }
  }

  // ── task-18: Auto Rewrite entry, dialog, POST /api/rewrite ───────────────────
  var AGENT_CMD_KEY = 'autoatlas-studio:agent-cmd';
  var rewriteState = { busy: false, phase: 'form', taskId: null, result: null, error: '', request: null, startedAt: 0, timer: null, refreshing: false, refreshed: null };

  function rewriteOfflineReason() { return '执行改写需要本地引擎（atlas studio / 桌面版）；离线演示模式不可用。'; }
  function rewriteIsBusy() { return !!(rewriteState && rewriteState.busy); }
  function rewriteInPlaceSelected() { var r = $('#rewrite-mode-inplace'); return !!(r && r.checked); }
  function rewriteDirtyFiles() {
    var out = [];
    state.fileDocs.forEach(function (d) { if (fileDocIsDirty(d)) out.push(d.path); });
    out.sort(byString);
    return out;
  }
  function hideRewriteError() { rewriteState.error = ''; var e = $('#rewrite-error'); if (e) { e.hidden = true; e.textContent = ''; } }
  function setRewriteError(msg) {
    rewriteState.error = msg || '';
    var e = $('#rewrite-error');
    if (e) { e.textContent = msg || ''; e.hidden = !msg; }
  }
  function fmtRewriteMs(ms) {
    ms = Math.max(0, Number(ms) || 0);
    if (ms < 1000) return Math.round(ms) + ' ms';
    if (ms < 60000) return (ms / 1000).toFixed(1) + ' s';
    return Math.floor(ms / 60000) + 'm ' + Math.round((ms % 60000) / 1000) + 's';
  }
  function updateRewriteElapsed() { var el = $('#rewrite-elapsed'); if (el) el.textContent = Math.max(0, Math.round((Date.now() - rewriteState.startedAt) / 1000)) + 's'; }
  function stopRewriteTimer() { if (rewriteState.timer) { clearInterval(rewriteState.timer); rewriteState.timer = null; } }
  function startRewriteTimer() { stopRewriteTimer(); rewriteState.startedAt = Date.now(); updateRewriteElapsed(); rewriteState.timer = setInterval(updateRewriteElapsed, 1000); }
  function updateRewriteWarning() {
    var warn = $('#rewrite-inplace-warning'); if (!warn) return;
    var inPlace = rewriteInPlaceSelected();
    warn.hidden = !(inPlace && rewriteState.phase === 'form');
    var dirty = rewriteDirtyFiles();
    var dn = $('#rewrite-dirty-note');
    if (dn) {
      if (inPlace && dirty.length) {
        dn.hidden = false;
        dn.innerHTML = '<b>检测到 ' + dirty.length + ' 个未保存的文件：</b><code>' + dirty.slice(0, 6).map(esc).join('</code>、<code>') + '</code>' + (dirty.length > 6 ? ' 等' : '') + '。原位运行前必须先保存或关闭它们——否则会被阻止提交，避免覆盖未保存内容。';
      } else { dn.hidden = true; dn.innerHTML = ''; }
    }
    var start = $('#rewrite-start');
    if (start && !rewriteState.busy) start.innerHTML = icon('bolt') + '<span>' + (inPlace ? '确认原位运行' : '开始改写') + '</span>';
  }
  function syncRewriteControls() {
    var dlg = $('#dlg-rewrite'); if (!dlg) return;
    var busy = !!rewriteState.busy, result = rewriteState.phase === 'result';
    dlg.classList.toggle('is-running', busy);
    dlg.setAttribute('aria-busy', busy ? 'true' : 'false');
    var form = $('#rewrite-form-view'), res = $('#rewrite-result-view');
    if (form) form.hidden = result;
    if (res) res.hidden = !result;
    if (form) $$('input, button', form).forEach(function (el) { el.disabled = busy; });
    ['#rewrite-close-x', '#rewrite-cancel', '#rewrite-start'].forEach(function (s) { var el = $(s); if (el) el.disabled = busy; });
    if ($('#rewrite-cancel')) $('#rewrite-cancel').hidden = result;
    if ($('#rewrite-start')) $('#rewrite-start').hidden = result;
    if ($('#rewrite-done')) $('#rewrite-done').hidden = !result;
    if ($('#rewrite-progress')) $('#rewrite-progress').hidden = !busy;
    var fn = $('#rewrite-foot-note');
    if (fn) fn.textContent = busy ? '正在执行… · 不可取消' : (result ? '运行已完成 · 同步结果' : '同步执行 · 可能数分钟');
    var start = $('#rewrite-start');
    if (start) start.innerHTML = busy ? '<span class="btn-spinner" aria-hidden="true"></span><span>正在执行…</span>' : icon('bolt') + '<span>' + (rewriteInPlaceSelected() ? '确认原位运行' : '开始改写') + '</span>';
    var x = $('#rewrite-close-x'); if (x) x.setAttribute('aria-disabled', busy ? 'true' : 'false');
    updateRewriteWarning();
  }
  function openRewriteDialog() {
    var cur = currentPromptTask();
    var dlg = $('#dlg-rewrite'); if (!dlg) return;
    if (dlg.open) return;
    if (state.connection !== 'api') { showToast(rewriteOfflineReason(), 'warn'); return; }
    if (!cur || !cur.task) { showToast('请先打开一个任务的 Prompt 标签，再执行改写。', 'warn'); return; }
    if (!cur.prompt) { showToast('这个任务还没有生成 Prompt，无法执行改写。', 'warn'); return; }
    closePopups(); hideEdgeTip(); leaveEdge(); closeQuickOpen(false);
    rewriteState.busy = false; rewriteState.phase = 'form'; rewriteState.taskId = cur.taskId; rewriteState.result = null; rewriteState.error = ''; rewriteState.request = null; rewriteState.refreshing = false; rewriteState.refreshed = null; stopRewriteTimer();
    var title = $('#dlg-rewrite-title'); if (title) title.textContent = '执行 Auto Rewrite — ' + cur.taskId;
    var tid = $('#rewrite-task-id'); if (tid) tid.textContent = cur.taskId;
    var ttl = $('#rewrite-task-title'); if (ttl) ttl.textContent = (cur.task && cur.task.title) ? '· ' + cur.task.title : '';
    var stored = ''; try { stored = localStorage.getItem(AGENT_CMD_KEY) || ''; } catch (e) {}
    var cmd = $('#rewrite-agent-cmd'); if (cmd) cmd.value = stored;
    $$('input[name="rewrite-mode"]').forEach(function (r) { r.checked = (r.value === 'isolated'); });
    var ma = $('#rewrite-max-attempts'); if (ma) ma.value = '3';
    var rc = $('#rewrite-run-commands'); if (rc) rc.checked = false;
    setRewriteError('');
    var res = $('#rewrite-result-view'); if (res) res.innerHTML = '';
    syncRewriteControls();
    dlg.showModal();
    setTimeout(function () { try { var i = $('#rewrite-agent-cmd'); if (i && dlg.open && document.activeElement !== i) { i.focus(); if (i.value) i.select(); } } catch (e) {} }, 30);
  }
  function bindRewriteUi() {
    var dlg = $('#dlg-rewrite'); if (!dlg) return;
    dlg.addEventListener('cancel', function (e) {
      if (!rewriteState.busy) return;
      e.preventDefault(); e.stopPropagation();
      showToast('正在执行 Auto Rewrite，暂时无法取消或关闭；请等待完成。', 'info');
    });
    dlg.addEventListener('close', function () { stopRewriteTimer(); });
    var start = $('#rewrite-start'); if (start) start.addEventListener('click', submitRewrite);
    var cmd = $('#rewrite-agent-cmd'); if (cmd) cmd.addEventListener('input', function () {
      try { if (cmd.value) localStorage.setItem(AGENT_CMD_KEY, cmd.value); else localStorage.removeItem(AGENT_CMD_KEY); } catch (e) {}
      if (!$('#rewrite-error').hidden) hideRewriteError();
    });
    $$('input[name="rewrite-mode"]').forEach(function (r) { r.addEventListener('change', function () { hideRewriteError(); updateRewriteWarning(); }); });
    var ma = $('#rewrite-max-attempts'); if (ma) ma.addEventListener('input', function () { if (!$('#rewrite-error').hidden) hideRewriteError(); });
    var rc = $('#rewrite-run-commands'); if (rc) rc.addEventListener('change', function () { if (!$('#rewrite-error').hidden) hideRewriteError(); });
  }
  async function submitRewrite() {
    var dlg = $('#dlg-rewrite');
    if (rewriteState.busy || !dlg || !dlg.open) return;
    if (state.connection !== 'api') { setRewriteError(rewriteOfflineReason()); return; }
    var cur = currentPromptTask();
    if (!cur || !cur.task || !cur.prompt) { setRewriteError('当前 Prompt 任务已失效（可能已重新载入状态）；请关闭对话框，重新编译并从构建计划重新打开该任务。'); return; }
    var cmdEl = $('#rewrite-agent-cmd'), maEl = $('#rewrite-max-attempts');
    var rawCmd = cmdEl ? String(cmdEl.value || '') : '';
    var cmd = rawCmd.trim();
    var maRaw = maEl ? String(maEl.value || '').trim() : '';
    var ma = Number(maRaw);
    var inPlace = rewriteInPlaceSelected();
    var runCommands = !!($('#rewrite-run-commands') && $('#rewrite-run-commands').checked);
    hideRewriteError();
    if (!cmd) { setRewriteError('请填写 agent 命令（必填）。该字符串会作为 shell 命令执行。'); try { cmdEl.focus(); } catch (e) {} return; }
    if (cmd.length > 4000) { setRewriteError('agent 命令过长（最多 4000 字符）。'); try { cmdEl.focus(); } catch (e) {} return; }
    if (!maRaw || !/^\d+$/.test(maRaw) || !Number.isInteger(ma) || ma < 1 || ma > 20) { setRewriteError('最大尝试次数（maxAttempts）必须是 1–20 的整数。'); try { maEl.focus(); maEl.select(); } catch (e) {} return; }
    if (inPlace) {
      var dirty = rewriteDirtyFiles();
      if (dirty.length) {
        setRewriteError('原位运行前请先保存或关闭未保存的文件：' + dirty.slice(0, 8).join('、') + (dirty.length > 8 ? ' 等' : '') + '。这些未保存内容可能被覆盖，已阻止提交。');
        return;
      }
    }
    var body = { taskId: cur.taskId, agentCmd: cmd, inPlace: inPlace, maxAttempts: ma, runCommands: runCommands };
    try { localStorage.setItem(AGENT_CMD_KEY, rawCmd); } catch (e) {}
    rewriteState.busy = true; rewriteState.phase = 'form'; rewriteState.error = ''; rewriteState.result = null; rewriteState.request = body; rewriteState.refreshed = null; rewriteState.refreshing = false;
    syncRewriteControls();
    startRewriteTimer();
    try {
      var res = await fetch('/api/rewrite', { method: 'POST', headers: { 'Content-Type': 'application/json', Accept: 'application/json' }, body: JSON.stringify(body) });
      var data = null; try { data = await res.json(); } catch (e) { data = null; }
      if (res.status === 409) {
        throw new Error('已有改写正在运行。' + (data && data.error ? '（' + String(data.error) + '）' : '') + ' 请等它完成后重试。');
      }
      if (!res.ok) {
        var em = (data && data.error) ? String(data.error) : ('HTTP ' + res.status + (res.statusText ? ' ' + res.statusText : ''));
        throw new Error((res.status === 400 ? '请求无效：' : res.status === 500 ? '服务端错误：' : '执行失败（HTTP ' + res.status + '）：') + em);
      }
      if (!data || data.completed !== true || !data.run || typeof data.run !== 'object') throw new Error('响应格式不符合约定：缺少 completed:true 或 run.json 内容。');
      stopRewriteTimer(); rewriteState.busy = false; rewriteState.phase = 'result';
      rewriteState.result = { response: data, request: body, taskId: cur.taskId, inPlace: inPlace };
      renderRewriteResult();
      syncRewriteControls();
      try { var rv = $('#rewrite-result-view'); if (rv && dlg.open) rv.focus({ preventScroll: true }); } catch (e) {}
      reloadEvidenceAndRuns({ silent: true }); // task-33/35: best-effort refresh after a rewrite run (new run listing + evidence)
      if (inPlace) reloadAfterRewrite();
    } catch (err) {
      stopRewriteTimer(); rewriteState.busy = false; rewriteState.phase = 'form';
      var msg = (err && err.message) ? err.message : String(err);
      if (!/^(已有改写正在运行|请求无效|服务端错误|执行失败|响应格式)/.test(msg)) msg = '执行改写失败：' + msg;
      setRewriteError(msg);
      syncRewriteControls();
      var er = $('#rewrite-error'); if (er) { try { er.scrollIntoView({ block: 'nearest' }); } catch (e) {} }
    }
  }
  function rewriteBadgeInfo(status) {
    var s = String(status || 'error');
    if (s === 'passed') return { cls: 'is-green', icon: 'check', note: '最终验证通过' };
    if (s === 'already_green') return { cls: 'is-green', icon: 'check', note: '运行前已经是绿色，无需改写' };
    if (s === 'exhausted') return { cls: 'is-amber', icon: 'warning', note: '尝试次数耗尽，仍未通过验证' };
    if (s === 'violation') return { cls: 'is-red', icon: 'error-fill', note: '检测到策略 / 作用域违规' };
    if (s === 'budget_exceeded') return { cls: 'is-red', icon: 'error-fill', note: '超出时间或变更文件预算' };
    if (s === 'error') return { cls: 'is-red', icon: 'error-fill', note: '运行过程出错' };
    return { cls: 'is-neutral', icon: 'info', note: '' };
  }
  function updateRewriteRefreshNote() {
    var box = $('#rewrite-refresh-box'); if (!box) return;
    var note = $('#rewrite-refresh-note'); var btn = $('#rewrite-reload-state');
    if (!note) return;
    var text = '', warn = false;
    if (rewriteState.refreshing) text = '正在按既有流程重新载入项目状态…（若有已打开的标签或待确认变更，会先出现既有确认）';
    else if (rewriteState.refreshed === true) text = '已重新载入项目状态：画布 / 文件已按磁盘更新；已打开的编辑 / Prompt 标签与待确认变更按既有重载规则处理。';
    else if (rewriteState.refreshed === false) { warn = true; text = '项目状态尚未刷新（重新载入被取消），当前仍是运行前内容。原位运行可能已改动源文件——请手动重新载入后再继续编辑。'; }
    else text = '原位运行完成后会按既有确认流程重新载入项目状态。';
    box.classList.toggle('is-warn', warn);
    note.textContent = text;
    if (btn) btn.disabled = !!rewriteState.refreshing;
  }
  async function reloadAfterRewrite() {
    if (rewriteState.refreshing) return;
    rewriteState.refreshing = true; rewriteState.refreshed = null;
    updateRewriteRefreshNote();
    var ok = false;
    try { ok = await loadState(true); } catch (e) { ok = false; }
    rewriteState.refreshing = false; rewriteState.refreshed = !!ok;
    updateRewriteRefreshNote();
  }
  function renderRewriteResult() {
    var el = $('#rewrite-result-view'); if (!el) return;
    var st = rewriteState.result; if (!st) { el.innerHTML = ''; return; }
    var resp = st.response || {}; var run = resp.run || {};
    var status = String(run.status || 'error');
    var info = rewriteBadgeInfo(status);
    var exitCode = resp.exitCode !== undefined ? resp.exitCode : run.exitCode;
    var attempts = Array.isArray(run.attempts) ? run.attempts.length : 0;
    var maxA = run.maxAttempts !== undefined ? run.maxAttempts : (st.request ? st.request.maxAttempts : '—');
    var modeInPlace = !!st.inPlace || run.mode === 'in-place';
    var runDir = run.runDir || ('.autoatlas/runs/' + (resp.runId || run.runId || ''));
    var changed = Array.isArray(run.changedFiles) && run.changedFiles.length ? run.changedFiles.slice() : [];
    var fcs = Array.isArray(run.fileChanges) ? run.fileChanges : [];
    var fcByPath = new Map();
    fcs.forEach(function (fc) { if (fc && fc.path) fcByPath.set(fc.path, fc.status || ''); });
    if (!changed.length) changed = fcs.map(function (fc) { return fc && fc.path ? fc.path : ''; }).filter(Boolean);
    var violations = Array.isArray(run.policyViolations) ? run.policyViolations : [];
    var outScope = Array.isArray(run.outOfScopeFiles) ? run.outOfScopeFiles : [];
    var warnings = Array.isArray(run.warnings) ? run.warnings : [];
    var budget = run.budget || {};
    var html = '';
    html += '<div class="rw-result">';
    html += '<div class="rw-result-top"><span class="rw-badge ' + info.cls + '" id="rewrite-status-badge">' + icon(info.icon) + '<span>' + esc(status) + '</span></span>' +
      (info.note ? '<span class="rw-badge-note">' + esc(info.note) + '</span>' : '') +
      '<span class="rw-chip' + (modeInPlace ? ' is-inplace' : '') + '">' + (modeInPlace ? '原位运行 · in-place' : '隔离运行 · isolated') + '</span></div>';
    var verdictStr = run.finalVerdict == null ? '—' : String(run.finalVerdict);
    var verdictCls = /^pass/i.test(verdictStr) ? 'is-good' : (/blocked|fail|error/i.test(verdictStr) ? 'is-bad' : '');
    var meta = [
      ['exitCode', exitCode === undefined || exitCode === null ? '—' : String(exitCode), exitCode === 0 ? 'is-good' : 'is-bad'],
      ['attempts', attempts + ' / ' + maxA, ''],
      ['finalVerdict', verdictStr, verdictCls],
      ['finalBlocking', run.finalBlocking == null ? '—' : String(run.finalBlocking), (run.finalBlocking || 0) > 0 ? 'is-bad' : (run.finalBlocking === 0 ? 'is-good' : '')],
      ['stopReason', run.stopReason == null ? '—' : String(run.stopReason), ''],
      ['budget.exceeded', budget.exceeded ? 'true' : 'false', budget.exceeded ? 'is-bad' : 'is-good'],
      ['restored', modeInPlace ? (run.restored ? 'true（已回滚）' : 'false（未回滚）') : (run.restored ? 'true' : 'false'), run.restored ? 'is-good' : (modeInPlace ? 'is-warn' : '')]
    ];
    if (run.finalAdvisory !== undefined && run.finalAdvisory !== null) meta.push(['finalAdvisory', String(run.finalAdvisory), '']);
    if (run.task) meta.push(['task', String(run.task), '']);
    html += '<div class="rw-meta-grid">' + meta.map(function (m) {
      return '<div class="rw-meta-item"><span class="rw-meta-k">' + esc(m[0]) + '</span><span class="rw-meta-v ' + (m[2] || '') + '">' + esc(m[1]) + '</span></div>';
    }).join('') + '</div>';
    if (run.error) html += '<div class="rw-errline"><b>run.error：</b>' + esc(String(run.error)) + '</div>';
    if (budget.exceeded) html += '<div class="rw-warnline"><b>预算超限：</b>exceededBy=' + esc((Array.isArray(budget.exceededBy) ? budget.exceededBy.join(', ') : '—')) + ' · observedChangedFiles=' + esc(String(budget.observedChangedFiles == null ? '—' : budget.observedChangedFiles)) + ' · elapsed=' + esc(fmtRewriteMs(budget.elapsedMs)) + '</div>';
    if (warnings.length) html += '<div class="rw-warnline"><b>warnings：</b>' + warnings.map(function (w) { return esc(String(w)); }).join('<br>') + '</div>';
    if (violations.length) {
      html += '<div class="rw-section"><div class="rw-section-title is-bad">' + icon('error-fill') + '<span>policyViolations（策略 / 基线文件被改动）</span><span class="rw-count">' + violations.length + '</span></div><ul class="rw-inline-list">' + violations.map(function (v) { return '<li class="is-bad">' + esc(String(v)) + '</li>'; }).join('') + '</ul></div>';
    }
    if (outScope.length) {
      html += '<div class="rw-section"><div class="rw-section-title is-warn">' + icon('warning') + '<span>outOfScopeFiles（越出允许范围）</span><span class="rw-count">' + outScope.length + '</span></div><ul class="rw-inline-list">' + outScope.map(function (v) { return '<li class="is-warn">' + esc(String(v)) + '</li>'; }).join('') + '</ul></div>';
    }
    html += '<div class="rw-section"><div class="rw-section-title">' + icon('file') + '<span>changedFiles（相对比较根）</span><span class="rw-count">' + changed.length + '</span></div>';
    if (changed.length) {
      var shown = changed.slice(0, 40);
      html += '<ul class="rw-filelist">' + shown.map(function (p) {
        var fs = fcByPath.get(p) || '';
        var sym = fs === 'added' ? '+' : (fs === 'deleted' ? '−' : (fs === 'modified' ? 'M' : '·'));
        return '<li><span class="rw-fs is-' + esc(fs || 'unknown') + '">' + sym + '</span><span>' + esc(String(p)) + '</span></li>';
      }).join('') + '</ul>';
      if (changed.length > shown.length) html += '<div class="rw-more">… 另有 ' + (changed.length - shown.length) + ' 个文件，见 run.json 的 changedFiles / fileChanges。</div>';
    } else {
      html += '<div class="rw-more">（没有文件变更）</div>';
    }
    html += '</div>';
    html += '<div class="rw-runline"><span>运行记录：</span><code id="rewrite-run-dir">' + esc(runDir) + '</code>' +
      '<button type="button" class="btn btn-sm rw-copy-run" data-action="copy-run-dir" data-path="' + esc(runDir) + '">' + icon('copy') + '<span>复制路径</span></button></div>';
    var summary = typeof resp.summary === 'string' ? resp.summary : '';
    html += '<div class="rw-section rw-summary-wrap"><div class="rw-section-title">' + icon('code') + '<span>summary.md</span><span class="rw-count">' + esc(String((summary || '').length)) + ' chars</span></div>' +
      '<pre class="rw-summary' + (summary.trim() ? '' : ' is-empty') + '" id="rewrite-summary" tabindex="0" aria-label="运行 summary.md">' + (summary.trim() ? esc(summary) : '（summary.md 为空）') + '</pre></div>';
    if (modeInPlace) {
      html += '<div class="rw-refresh" id="rewrite-refresh-box"><div class="rw-refresh-note" id="rewrite-refresh-note"></div><button type="button" class="btn btn-sm" id="rewrite-reload-state" data-action="rewrite-reload">重新载入项目状态</button></div>';
    } else {
      html += '<p class="rw-hint-block">隔离运行没有改动当前项目源文件；本次结果在运行目录的 workspace 中，无需刷新源码状态。</p>';
    }
    html += '</div>';
    el.innerHTML = html;
    updateRewriteRefreshNote();
  }

  // ── formatting helpers ──────────────────────────────────────────────────────
  function langOfModule(m) {
    var fs = D.filesByModule.get(m.path) || [];
    return (fs[0] && fs[0].language) || '';
  }
  function flagsTitle(m) {
    var list = D.moduleFindings.get(m.path) || [];
    if (!list.length) return '';
    return list.length + ' 项发现涉及此模块：' + list.map(function (f) { return f.title + ' (' + f.ruleId + ')'; }).join('；');
  }
  function kindChip(kind) {
    var k = String(kind || 'task').toLowerCase();
    var cls = (k === 'boundary' || k === 'refactor' || k === 'structure') ? 'kind-' + k : '';
    return '<span class="chip ' + cls + '">' + esc(kind || 'task') + '</span>';
  }
  function dirIconClass(name) {
    var k = String(name || '').split('/')[0];
    if (k === 'ts') return 'f-dir-ts';
    if (k === 'python') return 'f-dir-python';
    if (k === 'java') return 'f-dir-java';
    if (k === 'cpp') return 'f-dir-cpp';
    return 'f-dir';
  }
  function tabLabel(id) {
    if (id === 'architecture') return 'Architecture.atlas';
    if (id === 'quality') return 'quality.yaml';
    if (id === 'assessment') return 'assessment.json';
    if (id.indexOf('file:') === 0) return id.slice(5);
    if (id.indexOf('prompt:') === 0) return id.slice(7) + ' · Prompt';
    return id;
  }

  // ── render: toolbar/context ─────────────────────────────────────────────────
  function renderToolbarContext() {
    var el = $('#toolbar-context');
    if (!el) return;
    if (state.mode) {
      if (state.mode.kind === 'moveFile') {
        el.innerHTML = '<span class="tc-mode">移入模块</span> · <code>' + esc(shortName(state.mode.file)) + '</code> → 点击目标';
        el.title = '移动 ' + state.mode.file + '：点击要移入的目标模块（Esc 取消）';
      } else {
        el.innerHTML = '<span class="tc-mode">' + (state.mode.kind === 'forbid' ? '禁止依赖' : '允许依赖') + '</span> · <code>' + esc(state.mode.from) + '</code> → 点击目标';
        el.title = (state.mode.kind === 'forbid' ? '禁止 ' : '允许 ') + state.mode.from + ' → 目标模块；点击画布上的目标模块完成（Esc 取消）';
      }
    } else if (state.selected) {
      el.innerHTML = '已选 <code>' + esc(state.selected) + '</code>';
      el.title = '当前选中：' + state.selected;
    } else {
      el.textContent = '未选择模块';
      el.title = '未选择模块';
    }
  }

  // ── render: tabs ────────────────────────────────────────────────────────────
  function renderTabs() {
    var el = $('#editor-tabs');
    if (!el) return;
    var focusKey = captureFocus(el);
    var dirty = state.ops.length > 0 && !(state.plan && state.plan.signature === opsSig());
    var html = '';
    var baseTabs = [
      { id: 'architecture', label: 'Architecture.atlas', ic: 'map', cls: '' },
      { id: 'quality', label: 'quality.yaml', ic: 'code', cls: '' },
      { id: 'assessment', label: 'assessment.json', ic: 'file', cls: '' }
    ];
    baseTabs.forEach(function (t) {
      var active = state.tab === t.id;
      var title = t.label;
      if (t.id === 'architecture' && dirty) title = t.label + ' — 有 ' + state.ops.length + ' 项待确认变更尚未编译';
      html += '<div class="etab' + (active ? ' is-active' : '') + '" role="tab" tabindex="' + (active ? '0' : '-1') + '" data-tab="' + t.id + '" data-focus-key="tab:' + t.id + '" aria-selected="' + active + '" title="' + esc(title) + '">' +
        '<span class="etab-ico">' + icon(t.ic) + '</span><span class="etab-name">' + esc(t.label) + '</span>' +
        (t.id === 'architecture' && dirty ? '<span class="etab-mod" aria-label="有未编译的待确认变更"></span>' : '') +
        '</div>';
    });
    state.fileTabs.forEach(function (ft) {
      var id = 'file:' + ft.path;
      var active = state.tab === id;
      var doc = state.fileDocs.get(ft.path);
      var dirtyFile = fileDocIsDirty(doc);
      var f = D.fileByPath.get(ft.path);
      var k = langKind(f ? f.language : '');
      var label = fileTabLabel(ft.path);
      var title = ft.path + (dirtyFile ? ' — 有未保存的更改' : '') + ' — 可编辑（Ctrl+S 保存）';
      html += '<div class="etab is-file' + (active ? ' is-active' : '') + '" role="tab" tabindex="' + (active ? '0' : '-1') + '" data-tab="' + esc(id) + '" data-focus-key="tab:' + esc(id) + '" aria-selected="' + active + '" title="' + esc(title) + '">' +
        '<span class="etab-ico" style="color:' + LANG_META[k].color + '">' + icon('file') + '</span><span class="etab-name">' + esc(label) + '</span>' +
        (dirtyFile ? '<span class="etab-mod" aria-label="有未保存的更改"></span>' : '') +
        '<button type="button" class="etab-close" data-close-file="' + esc(ft.path) + '" title="关闭 ' + esc(basename(ft.path)) + '" aria-label="关闭 ' + esc(ft.path) + '">' + icon('x') + '</button>' +
        '</div>';
    });
    state.promptTabs.forEach(function (pt) {
      var id = 'prompt:' + pt.taskId;
      var active = state.tab === id;
      var title = pt.taskId + ' · ' + (pt.title || 'Prompt');
      html += '<div class="etab is-prompt' + (active ? ' is-active' : '') + '" role="tab" tabindex="' + (active ? '0' : '-1') + '" data-tab="' + esc(id) + '" data-focus-key="tab:' + esc(id) + '" aria-selected="' + active + '" title="' + esc(title) + '">' +
        '<span class="etab-ico">' + icon('sparkle') + '</span><span class="etab-name">' + esc(pt.taskId + ' · Prompt') + '</span>' +
        '<button type="button" class="etab-close" data-close-task="' + esc(pt.taskId) + '" title="关闭 ' + esc(pt.taskId) + ' Prompt 标签" aria-label="关闭 ' + esc(pt.taskId) + ' Prompt 标签">' + icon('x') + '</button>' +
        '</div>';
    });
    el.innerHTML = html;
    restoreFocus(el, focusKey);
  }

  // ── render: breadcrumbs ─────────────────────────────────────────────────────
  function renderBreadcrumb() {
    var el = $('#breadcrumbs');
    if (!el) return;
    var repo = esc(state.repo);
    var sep = '<span class="crumb-sep" aria-hidden="true">›</span>';
    var html = '';
    if (state.tab === 'architecture') {
      html = '<span class="crumb is-current">' + repo + '</span>' + sep + '<span class="crumb is-current">Architecture.atlas</span>' + sep + '<span class="crumb">结构蓝图</span>' +
        '<span class="crumb-right">目标蓝图 <span class="dot-sep">·</span> 仅生成计划，不改源码</span>';
    } else if (state.tab === 'quality') {
      html = '<span class="crumb is-current">' + repo + '</span>' + sep + '<span class="crumb">.autoatlas</span>' + sep + '<span class="crumb is-current">quality.yaml</span>' +
        '<span class="crumb-right">只读 <span class="dot-sep">·</span> 由 state.config 渲染 <span class="dot-sep">·</span> ' + (state.connection === 'api' ? '/api/state' : '离线演示数据') + '</span>';
    } else if (state.tab === 'assessment') {
      html = '<span class="crumb is-current">' + repo + '</span>' + sep + '<span class="crumb">.autoatlas</span>' + sep + '<span class="crumb is-current">assessment.json</span>' +
        '<span class="crumb-right">只读 <span class="dot-sep">·</span> 由 state.assessment 渲染 <span class="dot-sep">·</span> ' + (state.connection === 'api' ? '/api/state' : '离线演示数据') + '</span>';
    } else if (state.tab.indexOf('file:') === 0) {
      var fpath = state.tab.slice(5);
      var fdoc = state.fileDocs.get(fpath);
      var fdirty = fileDocIsDirty(fdoc);
      var fdir = dirname(fpath);
      html = '<span class="crumb is-current">' + repo + '</span>' + sep + (fdir ? '<span class="crumb">' + esc(fdir) + '</span>' + sep : '') + '<span class="crumb is-current">' + esc(basename(fpath)) + '</span>' +
        '<span class="crumb-right">' + (fdirty ? '<span style="color:#efc16b">● 未保存</span> <span class="dot-sep">·</span> ' : '') + '可编辑 <span class="dot-sep">·</span> Ctrl+S 保存 <span class="dot-sep">·</span> /api/file</span>';
    } else {
      var tid = state.tab.slice(7);
      var t = state.plan ? (state.plan.plan.tasks || []).filter(function (x) { return x.id === tid; })[0] : null;
      html = '<span class="crumb is-current">' + repo + '</span>' + sep + '<span class="crumb">构建计划</span>' + sep + '<span class="crumb is-current">' + esc(tid) + ' · ' + esc(t ? t.title : 'Prompt') + '</span>' +
        '<span class="crumb-right">只读 <span class="dot-sep">·</span> ' + (state.plan && state.plan.source === 'api' ? '/api/compile' : '离线模拟 Prompt') + '</span>';
    }
    el.innerHTML = html;
  }

  // ── render: project tree ────────────────────────────────────────────────────
  function flattenTreeRows() {
    var rows = [];
    function walk(node, depth) {
      if (node.type === 'dir') {
        var n = node, label = node.name, path = node.path;
        // compact single-child directory chains (not at the root's immediate children)
        if (depth >= 2) {
          while (n.children.length === 1 && n.children[0].type === 'dir') {
            n = n.children[0];
            label += '/' + n.name;
            path = n.path;
          }
        }
        var expanded = state.treeExpanded.has(path);
        rows.push({ kind: 'dir', depth: depth, label: depth === 0 ? label : label + '/', path: path, expanded: expanded, node: n, isRoot: depth === 0 });
        if (expanded) n.children.forEach(function (c) { walk(c, depth + 1); });
      } else {
        rows.push({ kind: node.type, depth: depth, node: node });
      }
    }
    walk(D.tree, 0);
    return rows;
  }
  function renderProjectTree() {
    var el = $('#project-tree');
    if (!el || !D) return;
    var focusKey = captureFocus(el);
    var prevTop = el.scrollTop;
    var rows = flattenTreeRows();
    var html = '';
    rows.forEach(function (row) {
      var pad = 5 + row.depth * 11;
      if (row.kind === 'dir') {
        var cls = 'tree-row is-dir' + (row.isRoot ? ' is-root' : '') + (row.expanded ? '' : ' is-collapsed');
        html += '<button type="button" class="' + cls + '" role="treeitem" aria-level="' + (row.depth + 1) + '" aria-expanded="' + row.expanded + '" style="padding-left:' + pad + 'px" data-tree-dir="' + esc(row.path) + '" data-focus-key="tree-dir:' + esc(row.path) + '" title="' + esc(row.path || state.repo) + '">' +
          '<span class="tree-chev">' + icon('chevron-down') + '</span>' +
          '<span class="tree-ico ' + (row.isRoot ? '' : dirIconClass(row.label)) + '">' + icon(row.expanded ? 'folder-open' : 'folder') + '</span>' +
          '<span class="tree-label">' + esc(row.label) + '</span></button>';
      } else if (row.kind === 'file') {
        var f = row.node;
        var k = langKind(f.language);
        var open = state.fileTabs.some(function (t) { return t.path === f.path; });
        var sel = state.tab === 'file:' + f.path; // selected only while its file tab is the active editor view
        html += '<button type="button" class="tree-row is-file' + (sel ? ' is-selected' : '') + (open ? ' is-open' : '') + '" role="treeitem" aria-level="' + (row.depth + 1) + '" aria-selected="' + sel + '" style="padding-left:' + pad + 'px" data-tree-file="' + esc(f.path) + '" data-focus-key="tree-file:' + esc(f.path) + '" title="' + esc(f.path + (f.isTest ? ' · test' : '') + ' — 打开到编辑器') + '">' +
          '<span class="tree-chev is-none">' + icon('chevron-right') + '</span>' +
          '<span class="tree-ico ' + LANG_META[k].fclass + '">' + icon('file') + '</span>' +
          '<span class="tree-label">' + esc(f.name) + '</span></button>';
      } else if (row.kind === 'data') {
        var dn = row.node;
        var dsel = state.tab === dn.open;
        html += '<button type="button" class="tree-row is-data' + (dsel ? ' is-selected' : '') + '" role="treeitem" aria-level="' + (row.depth + 1) + '" aria-selected="' + dsel + '" style="padding-left:' + pad + 'px" data-tree-data="' + esc(dn.open) + '" data-focus-key="tree-data:' + esc(dn.open) + '" title="' + esc(dn.path) + ' — 只读查看">' +
          '<span class="tree-chev is-none">' + icon('chevron-right') + '</span>' +
          '<span class="tree-ico ' + (dn.open === 'quality' ? 'f-yaml' : 'f-json') + '">' + icon('file') + '</span>' +
          '<span class="tree-label">' + esc(dn.name) + '</span></button>';
      }
    });
    el.innerHTML = html;
    el.scrollTop = prevTop;
    restoreFocus(el, focusKey);
    var foot = $('#project-foot');
    if (foot) foot.innerHTML = '<span><b>' + D.modules.length + '</b> modules</span><span><b>' + D.files.length + '</b> files · <b>' + D.stats.loc + '</b> LOC</span>';
  }

  // ── render: canvas ──────────────────────────────────────────────────────────
  function flagTitleFor(m) { return flagsTitle(m); }

  function moduleCardHtml(m, ctx) {
    var ops = ctx.ops;
    var rename = ops.renames.get(m.path);
    var name = rename ? shortName(rename) : m.name;
    var pathText = rename ? rename : (m.cardPath || m.path);
    var flags = D.moduleFlags.get(m.path);
    var expanded = state.expanded.has(m.path);
    var selected = state.selected === m.path;
    var cls = 'module-card';
    if (selected) cls += ' is-selected';
    if (ctx.armingSource === m.path) cls += ' is-arming-source';
    if (ctx.query && !ctx.matches.has(m.path)) cls += ' is-filtered-out';
    var lockOp = ops.locks.has(m.path);
    var evBadge = evidenceBadgeInfo(m);
    var titleBits = m.path + (rename ? ' · 待重命名 → ' + rename : '') + (lockOp ? ' · 契约待锁定' : '');
    var html = '<div class="' + cls + '" tabindex="0" role="group" aria-label="模块 ' + esc(m.path) + '：' + m.loc + ' LOC，' + m.files.length + ' 个文件，fanIn ' + m.fanIn + '，fanOut ' + m.fanOut + (flags ? '，' + flags.count + ' 项发现' : '') + (evBadge ? '，' + evBadge.aria : '') + '" data-module="' + esc(m.path) + '" data-focus-key="card:' + esc(m.path) + '">';
    html += '<div class="mc-head">' +
      '<button type="button" class="mc-expand" data-module="' + esc(m.path) + '" aria-expanded="' + expanded + '" aria-label="' + (expanded ? '收起' : '展开') + ' ' + esc(m.path) + ' 的文件" title="' + (expanded ? '收起文件' : '展开文件（双击卡片也可）') + '">' + icon('chevron-right') + '</button>' +
      '<span class="mc-name" title="' + esc(titleBits) + '">' + esc(name) + '</span>' +
      (rename ? '<span class="mc-pend-ico" title="待重命名：' + esc(m.path) + ' → ' + esc(rename) + '">' + icon('pencil') + '</span>' : '') +
      (lockOp ? '<span class="mc-lock" title="契约已锁定（待编译生效）">' + icon('lock') + '</span>' : '') +
      (evBadge ? evBadge.html : '') +
      (flags ? '<span class="flag-badge ' + (flags.level === 'error' ? 'is-error' : 'is-warn') + '" title="' + esc(flagsTitle(m)) + '" aria-label="' + flags.count + ' 项发现">' + icon('warning-fill') + '<span>' + flags.count + '</span></span>' : '') +
      '</div>';
    html += '<div class="mc-path" title="' + esc(pathText) + '">' + esc(pathText) + '</div>';
    html += '<div class="mc-meta" title="LOC · 文件数 · fanIn · fanOut"><span class="mc-loc">' + m.loc + ' LOC</span><span class="mc-dot">·</span><span>' + m.files.length + (m.files.length === 1 ? ' file' : ' files') + '</span><span class="mc-fan" title="fanIn ' + m.fanIn + ' · fanOut ' + m.fanOut + '">↑' + m.fanIn + ' ↓' + m.fanOut + '</span></div>';
    var incoming = ctx.incoming.get(m.path) || 0;
    if (incoming > 0) html += '<div class="mc-movein" title="待移入 ' + incoming + ' 个文件">' + icon('arrow-in') + '<span>＋' + incoming + ' 个文件待移入</span></div>';
    if (expanded && m.files.length) {
      html += '<div class="mc-files" role="group" aria-label="' + esc(m.path) + ' 的文件">';
      m.files.forEach(function (fp) {
        var f = D.fileByPath.get(fp) || { path: fp, language: '' };
        var mod = ops.moves.get(fp);
        var ext = ops.extractByFile.get(fp);
        var dest = mod || ext;
        var checked = state.extractSel.has(fp);
        var k = langKind(f.language);
        html += '<div class="file-row' + (f.isTest ? ' is-test' : '') + (dest ? ' has-dest' : '') + '" draggable="true" data-file-row="' + esc(fp) + '" data-file="' + esc(fp) + '" data-from-module="' + esc(m.path) + '" title="' + esc(fp + ' — 点文件名打开到编辑器；拖到另一个模块卡片以移动；勾选后可提取' + (dest ? '；' + (mod ? '待移入：' + mod : '待提取到：' + ext) : '')) + '">' +
          '<label class="file-check-hit" title="勾选用于提取（不打开文件）"><input type="checkbox" class="file-check" data-file="' + esc(fp) + '" data-focus-key="file:' + esc(fp) + '"' + (checked ? ' checked' : '') + ' aria-label="选择 ' + esc(fp) + ' 用于提取"></label>' +
          '<button type="button" class="file-open" data-action="open-file" data-file="' + esc(fp) + '" title="打开 ' + esc(fp) + '（Ctrl+P 快速打开）" aria-label="打开文件 ' + esc(fp) + '"><span class="file-ico ' + LANG_META[k].fclass + '">' + icon('file') + '</span><span class="file-name">' + esc(basename(fp)) + '</span></button>' +
          (dest ? '<span class="file-dest" title="' + esc(mod ? '待移入：' + mod : '待提取到：' + ext) + '">' + (mod ? '→ 移入 ' : '→ 提取到 ') + esc(shortName(dest)) + '</span>' : '') +
          '<span class="file-grip" aria-hidden="true">' + icon('grip') + '</span>' +
          '</div>';
      });
      html += '</div>';
    }
    html += '</div>';
    return html;
  }

  function ghostCardHtml(item, ctx) {
    var op = item.op;
    var files = (op.files || []).map(function (fp) { return D.fileByPath.get(fp); }).filter(Boolean);
    var cls = 'module-card is-ghost' + (ctx.query && !item.match ? ' is-filtered-out' : '');
    var html = '<div class="' + cls + '" data-ghost="' + esc(op.module) + '" aria-label="待提取的新模块 ' + esc(op.module) + '">';
    html += '<div class="mc-head"><span class="mc-expand" aria-hidden="true" style="visibility:hidden">' + icon('chevron-right') + '</span>' +
      '<span class="mc-name" title="待提取的新模块：' + esc(op.module) + '">' + esc(shortName(op.module)) + '</span>' +
      '<span class="mc-pend-ico" title="待提取的新模块">' + icon('extract') + '</span></div>';
    html += '<div class="mc-path" title="' + esc(op.module) + '">' + esc(op.module) + '</div>';
    html += '<div class="mc-meta"><span class="mc-loc">新模块</span><span class="mc-dot">·</span><span>' + files.length + (files.length === 1 ? ' file' : ' files') + '</span></div>';
    html += '<div class="mc-ghost-files">' + files.map(function (f) {
      return '<div class="ghost-file" title="' + esc(f.path) + '">' + icon('file') + '<span>' + esc(basename(f.path)) + '</span></div>';
    }).join('') + '</div>';
    html += '<div class="mc-ghost-note">待确认 · 编译后生成结构任务</div>';
    return html + '</div>';
  }

  function modulesForQuery(query) {
    var matches = new Set();
    if (!query) return matches;
    D.modules.forEach(function (m) {
      var hay = [m.name, m.path].concat(m.files).join('\n').toLowerCase();
      if (hay.indexOf(query) !== -1) matches.add(m.path);
    });
    return matches;
  }

  function renderCanvas() {
    var grid = $('#zone-grid');
    var scrollEl = $('#atlas-scroll');
    if (!grid || !scrollEl || !D) return;
    var focusKey = captureFocus(grid);
    var prevTop = scrollEl.scrollTop, prevLeft = scrollEl.scrollLeft;
    var query = state.filter.trim().toLowerCase();
    var matches = modulesForQuery(query);
    var ops = analyzeOps();
    var incoming = new Map();
    ops.moves.forEach(function (toModule) { incoming.set(toModule, (incoming.get(toModule) || 0) + 1); });

    var armingSource = state.mode ? state.mode.from : null;

    // pending extracts become dashed ghost cards inside a sensible zone
    var zoneIdxByKey = new Map(D.zones.map(function (z, i) { return [z.key, i]; }));
    var ghostsByZone = new Map();
    ops.extracts.forEach(function (item) {
      var op = item.op;
      var zi = zoneIdxByKey.has(topLevel(op.module)) ? zoneIdxByKey.get(topLevel(op.module)) : undefined;
      if (zi === undefined && op.files && op.files.length) {
        var f = D.fileByPath.get(op.files[0]);
        if (f) zi = zoneIdxByKey.get(topLevel(f.module));
      }
      if (zi === undefined && D.zones.length) zi = 0;
      if (zi === undefined) return;
      var match = !query || (op.module + '\n' + (op.files || []).join('\n')).toLowerCase().indexOf(query) !== -1;
      if (!ghostsByZone.has(zi)) ghostsByZone.set(zi, []);
      ghostsByZone.get(zi).push({ op: op, match: match });
    });

    var ctx = { ops: ops, query: query, matches: matches, armingSource: armingSource, incoming: incoming };

    var zonesHtml = '';
    var anyMatch = false;
    D.zones.forEach(function (z, zi) {
      var cards = '';
      z.modules.forEach(function (m) {
        cards += moduleCardHtml(m, ctx);
        if (!query || matches.has(m.path)) anyMatch = true;
      });
      (ghostsByZone.get(zi) || []).forEach(function (item) {
        if (!query || item.match) anyMatch = true;
        cards += ghostCardHtml(item, ctx);
      });
      var dot = '<span class="zone-dot" style="background:' + z.langMeta.color + '"></span>';
      zonesHtml += '<section class="zone" data-zone="' + esc(z.key) + '" aria-label="' + esc(z.label) + ' 分区">' +
        '<div class="zone-head">' + dot + '<span class="zone-name">' + esc(z.label) + '</span><span class="zone-lang" style="color:' + z.langMeta.color + '">' + esc(z.shortLang) + '</span><span class="zone-meta" title="' + esc(z.lang) + '">' + z.modules.length + ' modules</span></div>' +
        '<div class="zone-body">' + cards + '</div></section>';
    });

    grid.style.gridTemplateColumns = 'repeat(' + Math.max(1, D.zones.length) + ', minmax(0, 1fr))';
    grid.classList.toggle('is-arming', !!state.mode);

    var emptyEl = $('#canvas-empty');
    var showEmpty = false;
    var emptyHtml = '';
    if (!D.modules.length) {
      showEmpty = true;
      grid.innerHTML = '';
      emptyHtml = '<div class="ce-icon">' + icon('cube') + '</div><div class="ce-title">还没有可显示的模块</div>' +
        '<div class="ce-desc">projectMap.modules 为空。先运行 <code>atlas analyze</code> 生成项目地图，或重新载入状态。</div>' +
        '<div class="ce-actions"><button type="button" class="btn btn-sm" data-action="reload">' + icon('refresh') + '<span>重新载入状态</span></button></div>';
    } else if (query && !anyMatch) {
      showEmpty = true;
      grid.innerHTML = '';
      emptyHtml = '<div class="ce-icon">' + icon('search') + '</div><div class="ce-title">没有匹配 “' + esc(state.filter.trim()) + '” 的模块</div>' +
        '<div class="ce-desc">试试模块名、路径或文件名的一部分；也可以清除筛选回到完整蓝图。</div>' +
        '<div class="ce-actions"><button type="button" class="btn btn-sm" data-action="clear-filter">' + icon('x') + '<span>清除筛选</span></button></div>';
    } else {
      grid.innerHTML = zonesHtml;
    }
    if (emptyEl) {
      emptyEl.hidden = !showEmpty;
      if (showEmpty) emptyEl.innerHTML = emptyHtml;
    }

    // atlas sub-toolbar (stats + legend)
    var head = $('#atlas-head');
    if (head) {
      var statBits = '<span><b>' + D.stats.modules + '</b> modules</span><span class="sep">·</span><span><b>' + D.stats.files + '</b> files</span><span class="sep">·</span><span><b>' + D.stats.loc + '</b> LOC</span><span class="sep">·</span><span><b>' + D.stats.edges + '</b> deps</span>';
      if (D.stats.findings) statBits += '<span class="sep opt">·</span><span class="opt"><b>' + D.stats.blocking + '</b> blockers</span>';
      head.innerHTML = '<div class="ah-stats">' + statBits + '</div>' +
        '<div class="ah-legend"><span class="lg"><span class="lg-line"></span>依赖</span><span class="lg"><span class="lg-line cycle"></span>循环</span><span class="lg"><span class="lg-line boundary"></span>边界违规</span>' +
        (query ? '<span class="ah-filter-note">' + icon('search') + '筛选：“' + esc(state.filter.trim()) + '”</span>' : '') + '</div>';
    }

    // mode banner
    var mb = $('#mode-banner');
    if (mb) {
      if (state.mode) {
        var kind = state.mode.kind;
        var cls = 'mode-banner mode-' + (kind === 'moveFile' ? 'move' : kind);
        var body = '';
        if (kind === 'forbid') {
          body = '<span class="mb-ico">' + icon('ban') + '</span><span class="mb-text"><b>禁止依赖</b>：从 <code>' + esc(state.mode.from) + '</code> 选择目标模块</span><span class="mb-hint">点击目标模块完成</span>';
        } else if (kind === 'allow') {
          body = '<span class="mb-ico">' + icon('arrow-right') + '</span><span class="mb-text"><b>允许依赖</b>：从 <code>' + esc(state.mode.from) + '</code> 选择目标模块</span><span class="mb-hint">点击目标模块完成</span>';
        } else {
          body = '<span class="mb-ico">' + icon('arrow-right') + '</span><span class="mb-text"><b>移动文件</b>：<code>' + esc(state.mode.file) + '</code> → 选择目标模块</span><span class="mb-hint">点击目标模块完成</span>';
        }
        mb.className = cls;
        mb.hidden = false;
        mb.innerHTML = body + '<span class="mb-esc" aria-hidden="true">Esc</span><button type="button" class="icon-btn sm mb-cancel" data-action="cancel-mode" title="取消选择模式 (Esc)" aria-label="取消选择模式">' + icon('x') + '</button>';
      } else {
        mb.hidden = true;
        mb.innerHTML = '';
      }
    }

    restoreFocus(grid, focusKey);
    scrollEl.scrollTop = prevTop;
    scrollEl.scrollLeft = prevLeft;
  }

  // ── render: inspector ───────────────────────────────────────────────────────
  function inspectorEmptyHtml() {
    var as = D.as || {};
    var verdict = String(as.verdict || 'UNKNOWN');
    var m = as.metrics || {};
    var html = '<div class="insp-empty"><div class="ie-icon">' + icon('cube') + '</div><h2>选择一个模块</h2>' +
      '<p>在画布中点击模块卡片，查看路径、LOC、文件数、fanIn / fanOut 与 findings，并像重构 IDE 一样直接操作结构。</p></div>';
    html += '<div class="insp-section"><div class="sec-head">仓库概览<span class="sep"></span><span class="sec-hint">' + esc(state.connection === 'api' ? '来自当前分析' : '离线演示') + '</span></div><div class="kv-list">' +
      '<div class="kv"><span>Verdict</span><b class="verdict-' + esc(verdict) + '">' + esc(verdict) + '</b></div>' +
      '<div class="kv"><span>Modules</span><b>' + (m.modules != null ? m.modules : D.stats.modules) + '</b></div>' +
      '<div class="kv"><span>Files</span><b>' + (m.filesScanned != null ? m.filesScanned : D.stats.files) + ' · ' + (m.sourceFiles != null ? m.sourceFiles : D.stats.sourceFiles) + ' source</b></div>' +
      '<div class="kv"><span>Source LOC</span><b>' + (m.sourceLoc != null ? m.sourceLoc : D.stats.loc) + '</b></div>' +
      '<div class="kv"><span>Findings</span><b>' + D.findings.length + ' · ' + (as.blockingCount != null ? as.blockingCount : D.stats.blocking) + ' blocking</b></div>' +
      '</div></div>';
    var flagged = D.modules.filter(function (mo) { var f = D.moduleFlags.get(mo.path); return f && f.blocking > 0; })
      .sort(function (a, b) { return ((D.moduleFlags.get(b.path) || {}).blocking || 0) - ((D.moduleFlags.get(a.path) || {}).blocking || 0) || byString(a.path, b.path); }).slice(0, 4);
    if (flagged.length) {
      html += '<div class="insp-section"><div class="sec-head">问题最集中的模块<span class="sep"></span><span class="sec-hint">点击定位</span></div><div class="quick-list">' +
        flagged.map(function (mo) {
          var f = D.moduleFlags.get(mo.path);
          return '<button type="button" class="quick-item" data-action="quick-select" data-module="' + esc(mo.path) + '"><span class="sev-ico">' + icon('error-fill') + '</span><span class="qi-name">' + esc(mo.path) + '</span><span class="qi-count">' + f.blocking + '</span></button>';
        }).join('') + '</div></div>';
    }
    html += '<div class="insp-section"><div class="sec-head">开始</div><p class="insp-hint">点选模块 → 在「结构操作」中禁止 / 允许依赖或锁定契约；展开卡片可拖拽文件、勾选文件后提取新模块。</p></div>';
    return html;
  }

  function findingItemHtml(f, modulePath) {
    var info = D.involvement.get(f.id) || { primary: null, modules: new Set(), files: new Set() };
    var related = info.primary && info.primary !== modulePath;
    var open = state.focusFinding === f.id;
    var sevCls = f.blocking ? 'is-error' : 'is-warn';
    var ic = f.blocking ? 'error-fill' : 'warning-fill';
    var metaBits = [];
    metaBits.push(esc(f.id || ''));
    if (related) metaBits.push('关联 · 位于 ' + esc(info.primary || '其他模块'));
    else if (f.file) metaBits.push(esc(f.file + (f.line ? ':' + f.line : '')));
    var html = '<div class="finding-item ' + sevCls + (open ? ' is-open' : '') + '">' +
      '<button type="button" class="finding-row" data-finding="' + esc(f.id) + '" data-focus-key="finding:' + esc(f.id) + '" aria-expanded="' + open + '" title="' + esc(f.title + ' — ' + f.message) + '">' +
      '<span class="sev-ico">' + icon(ic) + '</span><span class="finding-title">' + esc(f.title || f.ruleId || 'Finding') + '</span>' +
      (related ? '<span class="rel-tag" title="finding 指向其他模块，但引用了此模块">关联</span>' : '') +
      '<span class="finding-rule">' + esc(f.ruleId || '') + '</span><span class="finding-chev">' + icon('chevron-right') + '</span></button>';
    if (open) {
      html += '<div class="finding-detail">' +
        '<p class="fd-msg">' + esc(f.message || '') + '</p>' +
        (f.evidence ? '<div class="fd-ev">' + esc(f.evidence) + '</div>' : '') +
        (f.remediation ? '<div class="fd-fix"><b>修复建议：</b>' + esc(f.remediation) + '</div>' : '') +
        '<div class="fd-meta">' + metaBits.map(function (x) { return '<span>' + x + '</span>'; }).join('') + (f.fingerprint ? '<span title="' + esc(f.fingerprint) + '">fingerprint ' + esc(String(f.fingerprint).slice(0, 22)) + '…</span>' : '') + '</div>' +
        '</div>';
    }
    return html + '</div>';
  }

  function inspectorModuleHtml(m) {
    var lm = LANG_META[langKind(langOfModule(m))];
    var flags = D.moduleFlags.get(m.path);
    var findings = D.moduleFindings.get(m.path) || [];
    var ops = analyzeOps();
    var mode = state.mode;
    var forbidArmed = mode && mode.kind === 'forbid' && mode.from === m.path;
    var allowArmed = mode && mode.kind === 'allow' && mode.from === m.path;
    var locked = ops.locks.has(m.path);
    var renamePending = ops.renames.get(m.path);
    var selFiles = Array.from(state.extractSel).sort(byString);

    var html = '<div class="insp-head">' +
      '<div class="insp-title-row"><h2 class="insp-name" title="' + esc(m.path) + '">' + esc(m.name) + '</h2>' +
      '<span class="lang-tag" style="color:' + lm.color + '" title="' + esc(langOfModule(m) || 'language') + '">' + esc(lm.short) + '</span></div>' +
      '<div class="insp-path" title="' + esc(m.path) + '"><span>' + esc(m.path) + '</span>' +
      '<button type="button" class="mini-icon-btn" data-action="copy-path" data-path="' + esc(m.path) + '" title="复制模块路径" aria-label="复制模块路径">' + icon('copy') + '</button></div>' +
      '</div>';

    html += '<div class="insp-section"><div class="sec-head">度量<span class="sep"></span><span class="sec-hint">projectMap.modules</span></div>' +
      '<div class="metric-grid">' +
      '<div class="metric" title="模块内文件 LOC 之和"><span class="metric-val">' + m.loc + '</span><span class="metric-label">LOC</span></div>' +
      '<div class="metric" title="模块内文件数"><span class="metric-val">' + m.files.length + '</span><span class="metric-label">files</span></div>' +
      '<div class="metric" title="fanIn：有多少模块依赖它"><span class="metric-val">' + m.fanIn + '</span><span class="metric-label">fanIn</span></div>' +
      '<div class="metric" title="fanOut：它依赖了多少模块"><span class="metric-val">' + m.fanOut + '</span><span class="metric-label">fanOut</span></div>' +
      '</div></div>';

    html += evidenceInspectorHtml(m);
    html += autoPanelHtml(); // task-41 C: evidence draft → save → explicit apply → approval-gated auto-rewrite

    html += '<div class="insp-section"><div class="sec-head">Findings<span class="sep"></span><span class="sec-count" title="涉及此模块的 findings 数">' + findings.length + '</span></div>';
    if (!findings.length) {
      html += '<div class="finding-ok">' + icon('check') + '<span>此模块没有被 assessment findings 引用。</span></div>';
    } else {
      html += '<div class="finding-list">' + findings.map(function (f) { return findingItemHtml(f, m.path); }).join('') + '</div>';
    }
    html += '</div>';

    html += '<div class="insp-section"><div class="sec-head">结构操作<span class="sep"></span><span class="sec-hint">只进入待确认列表</span></div>' +
      '<div class="action-grid">' +
      '<button type="button" class="act-btn act-forbid' + (forbidArmed ? ' is-armed' : '') + '" data-action="arm" data-kind="forbid" aria-pressed="' + !!forbidArmed + '">' + icon('ban') + '<span>' + (forbidArmed ? '选择目标…' : '禁止依赖') + '</span></button>' +
      '<button type="button" class="act-btn act-allow' + (allowArmed ? ' is-armed' : '') + '" data-action="arm" data-kind="allow" aria-pressed="' + !!allowArmed + '">' + icon('arrow-right') + '<span>' + (allowArmed ? '选择目标…' : '允许依赖') + '</span></button>' +
      '<button type="button" class="act-btn act-rename" data-action="open-rename" title="重命名模块 (F2)">' + icon('pencil') + '<span>重命名…</span></button>' +
      '<button type="button" class="act-btn act-lock" data-action="toggle-lock" title="' + (locked ? '再次点击解除待确认锁定' : '编译时把公共契约写入所有任务的不变量') + '">' + icon(locked ? 'unlock' : 'lock') + '<span>' + (locked ? '解除锁定' : '锁定契约') + '</span></button>' +
      '<button type="button" class="act-btn wide act-extract" data-action="open-extract" ' + (selFiles.length ? '' : 'disabled') + ' title="' + (selFiles.length ? '为所选文件输入新模块路径' : '先在画布上展开模块并勾选要提取的文件') + '">' + icon('extract') + '<span>提取为新模块…</span>' + (selFiles.length ? '<span class="act-count">' + selFiles.length + '</span>' : '') + '</button>' +
      '</div>';
    html += '<p class="insp-hint">先点「禁止依赖 / 允许依赖」，再在画布上点击目标模块；<kbd>Esc</kbd> 取消。也可以右键模块、文件或依赖连线。点卡片左上角的展开箭头勾选文件，可提取或拖拽移动。</p>';
    if (selFiles.length) {
      html += '<div class="extract-box has-files"><div class="ex-head"><span>已选 ' + selFiles.length + ' 个文件用于提取</span><span class="sep"></span><button type="button" class="ex-clear" data-action="extract-clear">清除选择</button></div><div class="ex-files">' + selFiles.map(esc).join('<br>') + '</div></div>';
    } else {
      html += '<div class="extract-box">点卡片左上角的展开箭头（或双击卡片）并勾选文件；已选 0 个文件时不能提取。</div>';
    }
    html += '</div>';

    if (renamePending) {
      html += '<div class="insp-section"><div class="sec-head">待确认的重命名</div><div class="extract-box has-files"><div class="ex-files">' + esc(m.path) + ' → ' + esc(renamePending) + '</div></div></div>';
    }
    return html;
  }

  function renderInspector() {
    var el = $('#inspector-body');
    if (!el || !D) return;
    var focusKey = captureFocus(el);
    var prevSel = el.dataset.sel || '';
    var prevTop = el.scrollTop;
    var m = state.selected && D.moduleByPath.get(state.selected);
    el.innerHTML = m ? inspectorModuleHtml(m) : inspectorEmptyHtml();
    el.dataset.sel = state.selected || '';
    el.scrollTop = prevSel === (state.selected || '') ? prevTop : 0;
    restoreFocus(el, focusKey);
    renderPendingDock();
  }

  function renderPendingDock() {
    var el = $('#pending-dock');
    if (!el) return;
    var focusKey = captureFocus(el);
    var n = state.ops.length;
    var list = '';
    if (n) {
      list = '<div class="pd-list">' + state.ops.map(function (op, i) {
        var k = opKind(op);
        return '<div class="pd-item"><span class="pd-kind k-' + k + '">' + icon(opKindIcon(k)) + '</span><span class="pd-text">' + opText(op) + '</span>' +
          '<button type="button" class="pd-remove" data-action="remove-op" data-index="' + i + '" title="移除这一笔" aria-label="移除：' + esc(opPlain(op)) + '">' + icon('x') + '</button></div>';
      }).join('') + '</div>';
    } else {
      list = '<div class="pd-empty">还没有变更。选中模块后，用上方操作或右键菜单开始重做架构；画布只改目标模型，不动源码。</div>';
    }
    el.innerHTML = '<div class="pd-head"><span class="pd-title">' + icon('pencil') + '<span>待确认变更</span><span class="pd-count' + (n ? '' : ' is-empty') + '">' + n + '</span></span>' +
      '<span class="pd-actions"><button type="button" class="pd-action" data-action="undo" ' + (n ? '' : 'disabled') + ' title="撤销最后一笔 (Ctrl+Z)">撤销</button><button type="button" class="pd-action" data-action="clear-ops" ' + (n ? '' : 'disabled') + ' title="清空全部待确认变更">清空</button></span></div>' + list;
    restoreFocus(el, focusKey);
  }

  // ── render: build plan ──────────────────────────────────────────────────────
  function taskCardHtml(t, prompts, activeTab) {
    var scope = Array.isArray(t.scope) ? t.scope : [];
    var deps = Array.isArray(t.dependsOn) ? t.dependsOn : [];
    var active = activeTab === 'prompt:' + t.id;
    return '<div class="task-card' + (active ? ' is-active' : '') + '" role="button" tabindex="0" data-action="open-prompt" data-task="' + esc(t.id) + '" data-focus-key="task:' + esc(t.id) + '" aria-label="打开 ' + esc(t.id) + ' 的 Prompt：' + esc(t.title || '') + '">' +
      '<div class="tc-top"><span class="tc-id">' + esc(t.id) + '</span>' + kindChip(t.kind) + '<span class="tc-open">打开 Prompt ' + icon('arrow-right') + '</span></div>' +
      '<div class="tc-title">' + esc(t.title || '(untitled task)') + '</div>' +
      '<div class="tc-row"><span class="tc-label">scope</span><ul class="tc-scope">' + (scope.length ? scope.map(function (s) { return '<li>' + esc(s) + '</li>'; }).join('') : '<li>—</li>') + '</ul></div>' +
      '<div class="tc-row"><span class="tc-label">dependsOn</span><div class="tc-deps">' + (deps.length ? deps.map(function (d) { return '<span class="chip dep">' + esc(d) + '</span>'; }).join('') : '<span class="none">无前置任务</span>') + '</div></div>' +
      '<button type="button" class="tc-copy" data-action="copy-prompt" data-task="' + esc(t.id) + '" title="复制 ' + esc(t.id) + ' 的 Prompt" aria-label="复制 ' + esc(t.id) + ' 的 Prompt">' + icon('copy') + '</button>' +
      '</div>';
  }

  function planIntroHtml() {
    var n = state.ops.length;
    return '<div class="plan-intro"><div class="pi-icon">' + icon('sparkle') + '</div>' +
      '<h2>把蓝图编译成任务</h2>' +
      '<p>AutoAtlas 会把当前 <b>' + n + '</b> 项待确认变更归一化、推导成任务 DAG，并为每个任务生成带 scope 的 Prompt。只生成计划，不会改动源码。</p>' +
      '<div class="pi-steps"><div class="pi-step"><span class="n">1</span><span>校验与归一化 · 收集目标结构操作</span></div><div class="pi-step"><span class="n">2</span><span>排序与依赖感知的任务 DAG</span></div><div class="pi-step"><span class="n">3</span><span>为每个任务切出 Prompt 与 scope</span></div></div>' +
      '<button type="button" class="btn btn-primary pi-compile" data-action="compile" ' + (state.compiling ? 'disabled' : '') + '>' + icon('play') + '<span>' + (state.compiling ? '正在编译…' : '编译计划') + '</span></button>' +
      '<p class="pi-note">Ctrl+Enter 编译。通过 <code>atlas studio</code> 访问时调用 <code>POST /api/compile</code>；离线打开时由 <code>demo-state.js</code> 的浏览器 mock 生成同形状结果，并在结果中标注「离线模拟」。</p></div>';
  }

  function renderPlan() {
    var el = $('#plan-body');
    if (!el || !D) return;
    var focusKey = captureFocus(el);
    var prevTop = el.scrollTop;
    var html = '';
    var compiling = state.compiling;
    var err = state.compileError;
    var planState = state.plan;

    if (compiling) {
      html += '<div class="plan-banner is-loading"><span class="bt-spinner" aria-hidden="true"></span><span>' + (state.connection === 'api' ? '正在请求 /api/compile，生成任务 DAG 与 Prompt…' : '正在用离线 mock 编译（不调用服务端）…') + '</span></div>';
    }
    if (err) {
      html += '<div class="plan-banner is-error" role="alert"><div class="pe-head">' + icon('error-fill') + '<span>编译失败</span></div><div class="pe-msg">' + esc(err) + '</div>' +
        '<div class="pe-actions"><button type="button" class="btn btn-sm" data-action="compile" ' + (compiling ? 'disabled' : '') + '>' + icon('refresh') + '<span>重试编译</span></button>' +
        (planState ? '<span style="font-size:10px;color:#b08c90">下面是上一次成功的编译结果。</span>' : '') + '</div></div>';
    }

    if (!planState) {
      if (!compiling && !err) html += planIntroHtml();
      if (err) {
        html += '<p class="plan-footnote">编译错误来自 ' + (state.connection === 'api' ? '本地引擎 /api/compile' : '离线 mock') + '；修复后重试。错误不会改动你的待确认变更。</p>';
      }
      el.innerHTML = html;
      el.scrollTop = 0;
      restoreFocus(el, focusKey);
      return;
    }

    var plan = planState.plan || {};
    var tasks = Array.isArray(plan.tasks) ? plan.tasks : [];
    var warnings = Array.isArray(plan.warnings) ? plan.warnings : [];
    var stale = state.plan.signature !== opsSig() || !!err;
    var sourceName = planState.source === 'mock' ? '离线模拟' : '本地引擎';
    var summary = plan.summary || (tasks.length + ' task(s), ' + warnings.length + ' warning(s)');

    html += '<div class="plan-top"><div class="pt-row"><span class="pt-summary">' + esc(summary) + '</span><span class="source-tag' + (planState.source === 'mock' ? ' is-mock' : '') + '" title="' + (planState.source === 'mock' ? '通过 studio/demo-state.js 的 mock compile 生成，不是服务端结果' : '来自 POST /api/compile') + '">' + sourceName + '</span></div>' +
      '<div class="pt-sub"><span>编译于 ' + esc(nowTime(planState.at)) + '</span><span>·</span><span>' + tasks.length + ' 个任务</span><span>·</span><span>' + warnings.length + ' 条警告</span><span>·</span><button type="button" class="link-btn" data-action="compile" ' + (compiling ? 'disabled' : '') + '>重新编译</button></div></div>';

    if (stale && !compiling) {
      html += '<div class="plan-banner is-stale">' + icon('warning') + '<span>' + (err ? '上一次编译失败，下面这份计划可能已过期。修复后请重新编译。' : '待确认变更已改动，此构建计划已过期。请重新编译后再使用。') + ' <button type="button" class="link-btn" data-action="compile">重新编译</button></span></div>';
    }

    if (warnings.length) {
      html += '<div class="plan-warnings"><div class="pw-head">' + icon('warning') + '<span>Warnings · ' + warnings.length + '</span></div>' +
        warnings.map(function (w) { return '<div class="pw-item"><span>' + esc(w) + '</span></div>'; }).join('') + '</div>';
    }

    if (tasks.length) {
      html += '<div class="plan-tasks">' + tasks.map(function (t) { return taskCardHtml(t, planState.prompts, state.tab); }).join('') + '</div>';
    } else {
      html += '<div class="plan-empty-tasks"><b>没有可执行的任务</b><span>本次编译没有产生代码任务。常见原因：只添加了 <code>allowEdge</code> / <code>lockContract</code> 这类策略操作（它们只进入 warnings），或 <code>forbidEdge</code> 没有找到现有依赖，或还没有任何待确认变更。</span></div>';
    }

    html += '<p class="plan-footnote">Plan schema ' + esc(plan.schemaVersion || '0.2') + ' · ' + (plan.ops ? plan.ops.length : 0) + ' 个 ops · 点击任务卡片查看完整 Prompt（复制按钮在打开后的 Prompt 标签与卡片悬停处）。</p>';
    if (planState.source === 'mock') {
      html += '<p class="plan-footnote">离线模拟只复刻服务端的确定性排序与任务字段；Prompt 不含真实文件上下文。通过 <code>atlas studio</code> 访问可得到带行号的真实上下文。</p>';
    }
    el.innerHTML = html;
    el.scrollTop = state.planScrollReset ? 0 : prevTop;
    state.planScrollReset = false;
    restoreFocus(el, focusKey);
  }

  // ── render: problems bottom panel ───────────────────────────────────────────
  function renderProblems() {
    var rowsEl = $('#problems-rows');
    if (!rowsEl || !D) return;
    var focusKey = captureFocus(rowsEl);
    var prevTop = rowsEl.scrollTop;
    var all = D.findings;
    var blocking = all.filter(function (f) { return !!f.blocking; });
    var advisory = all.filter(function (f) { return !f.blocking; });
    var filter = state.problemFilter;
    var list = filter === 'blocking' ? blocking : filter === 'advisory' ? advisory : all;

    var cntAll = $('#filter-count-all'), cntB = $('#filter-count-blocking'), cntA = $('#filter-count-advisory');
    if (cntAll) cntAll.textContent = String(all.length);
    if (cntB) cntB.textContent = String(blocking.length);
    if (cntA) cntA.textContent = String(advisory.length);
    $$('#bottom-panel .bp-filter').forEach(function (btn) { btn.classList.toggle('is-active', btn.dataset.filter === filter); });
    var pc = $('#problems-count');
    if (pc) pc.textContent = String(all.length);
    var sub = $('#bp-sub');
    if (sub) sub.textContent = state.repo + ' · ' + (D.as && D.as.verdict ? D.as.verdict : 'UNKNOWN') + ' · ' + blocking.length + ' blocking / ' + advisory.length + ' advisory';

    if (!list.length) {
      var msg = !all.length ? '没有问题：assessment.findings 为空。' : filter === 'blocking' ? '没有阻断问题（当前筛选：阻断）。' : filter === 'advisory' ? '没有提示问题（当前筛选：提示）。' : '没有匹配的问题。';
      rowsEl.innerHTML = '<div class="bp-empty">' + icon(all.length && filter !== 'all' ? 'info' : 'check') + '<span>' + esc(msg) + '</span></div>';
    } else {
      rowsEl.innerHTML = list.map(function (f) {
        var sel = state.focusFinding === f.id;
        var blockingRow = !!f.blocking;
        var loc = f.file ? (f.file + (f.line ? ':' + f.line : '')) : '—';
        var tip = [f.title, f.message, f.remediation ? '修复建议：' + f.remediation : ''].filter(Boolean).join('\n');
        return '<button type="button" class="problem-row ' + (blockingRow ? 'is-blocking' : 'is-advisory') + (sel ? ' is-selected' : '') + '" role="listitem" data-problem="' + esc(f.id) + '" data-focus-key="problem:' + esc(f.id) + '" aria-pressed="' + sel + '" title="' + esc(tip) + '">' +
          '<span class="pr-msg">' + icon(blockingRow ? 'error-fill' : 'warning-fill') + '<span class="pr-text">' + esc(f.message || f.title || '') + '</span></span>' +
          '<span class="pr-loc" title="' + esc(loc) + '">' + esc(loc) + '</span>' +
          '<span class="pr-rule" title="' + esc(f.ruleId || '') + '">' + esc(f.ruleId || '') + '</span></button>';
      }).join('');
    }
    rowsEl.scrollTop = prevTop;
    restoreFocus(rowsEl, focusKey);
  }

  // ── render: status + chrome state ───────────────────────────────────────────
  function renderStatus() {
    if (!D) return;
    var as = D.as || {};
    var pm = D.pm || {};
    var repo = state.repo || D.repo;
    $('#project-name').textContent = repo;
    $('#commit-label').textContent = pm.commit ? String(pm.commit).slice(0, 8) : 'working tree';
    $('#commit-chip').title = pm.commit ? 'commit ' + pm.commit : 'projectMap.commit = null（working tree）';

    var connLabel = state.connection === 'api' ? '本地引擎' : state.connection === 'demo' ? '离线演示' : '连接中…';
    $('#conn-label').textContent = connLabel;
    var connChip = $('#conn-chip');
    connChip.dataset.conn = state.connection;
    connChip.title = state.connection === 'api'
      ? '已连接 GET /api/state（Atlas Engine' + (as.provenance && as.provenance.version ? ' ' + as.provenance.version : '') + '）'
      : state.connection === 'demo'
        ? '未连接 Atlas 服务，使用 studio/demo-state.js 的 polyglot-demo 数据与浏览器 mock 编译' + (state.connDetail ? '（回退原因：' + state.connDetail + '）' : '')
        : '连接中…';
    var verdict = String(as.verdict || 'UNKNOWN');
    $('#gate-label').textContent = verdict;
    $('#gate-chip').dataset.verdict = verdict;
    var blk = Number.isFinite(as.blockingCount) ? as.blockingCount : D.stats.blocking;
    var adv = Number.isFinite(as.advisoryCount) ? as.advisoryCount : (D.findings.length - D.stats.blocking);
    $('#gate-chip').title = '质量门禁：' + verdict + ' · ' + blk + ' blocking · ' + adv + ' advisory。点击查看阻断问题。';

    var sbGate = $('#sb-gate');
    sbGate.dataset.verdict = verdict;
    $('#sb-gate-label').textContent = verdict;
    $('#sb-conn-label').textContent = connLabel;
    $('#sb-repo-label').textContent = repo + (pm.commit ? ' @ ' + String(pm.commit).slice(0, 7) : ' @ working tree');
    $('#sb-ops-label').textContent = '待确认 ' + state.ops.length;
    $('#sb-ops').classList.toggle('is-dirty', state.ops.length > 0);
    $('#sb-problems-label').textContent = 'Problems ' + D.findings.length;
    var version = as.provenance && as.provenance.version;
    $('#sb-engine').textContent = 'Atlas Engine' + (version ? ' ' + version : '');
    $('#sb-engine').title = as.provenance ? 'tool ' + (as.provenance.tool || 'autoatlas') + ' · profile ' + (as.provenance.profile || 'universal') + ' · generated ' + (as.provenance.analysisGeneratedAt || as.generatedAt || '') : 'Atlas Engine';
    $('#sb-mode').title = '当前编辑器视图：' + tabLabel(state.tab);
    updateDocTitle();
    var rb = $('#rail-problems-badge');
    if (rb) rb.hidden = D.findings.length === 0;
    var search = $('#module-search');
    if (search && search.value !== state.filter) search.value = state.filter;
    $('#app').dataset.conn = state.connection;
  }

  function applyChromeState() {
    var app = $('#app');
    if (!app) return;
    var n = state.ops.length;
    app.classList.toggle('is-project-closed', !state.projectOpen);
    app.classList.toggle('is-right-closed', !state.rightOpen);
    app.classList.toggle('is-bottom-collapsed', !!state.bottomCollapsed);
    app.classList.toggle('is-compiling', !!state.compiling);
    app.classList.remove('mode-forbid', 'mode-allow', 'mode-move');
    if (state.mode) app.classList.add('mode-' + state.mode.kind);
    app.style.setProperty('--bottom-h', state.bottomHeight + 'px');

    var leftOn = {
      project: state.leftActive === 'project' && state.projectOpen,
      architecture: state.leftActive === 'architecture' && state.tab === 'architecture',
      problems: state.leftActive === 'problems' && !state.bottomCollapsed
    };
    var leftOpen = { project: state.projectOpen, architecture: state.tab === 'architecture', problems: !state.bottomCollapsed };
    $$('.rail-left .rail-btn').forEach(function (b) {
      b.classList.toggle('is-active', !!leftOn[b.dataset.rail]);
      if (b.dataset.rail !== 'architecture') b.setAttribute('aria-pressed', String(!!leftOpen[b.dataset.rail]));
    });
    $$('.rail-right .rail-btn').forEach(function (b) {
      var on = state.rightOpen && state.rightTab === b.dataset.rail;
      b.classList.toggle('is-active', on);
      b.setAttribute('aria-pressed', String(on));
    });
    $$('.rtab').forEach(function (b) {
      var on = b.dataset.rtab === state.rightTab;
      b.classList.toggle('is-active', on);
      b.setAttribute('aria-selected', String(on));
    });
    var ip = $('#rtab-inspector'), pp = $('#rtab-plan');
    if (ip) ip.hidden = state.rightTab !== 'inspector';
    if (pp) pp.hidden = state.rightTab !== 'plan';

    $('#btn-undo').disabled = n === 0;
    $('#btn-clear').disabled = n === 0;
    $('#btn-project-toggle').setAttribute('aria-expanded', String(state.projectOpen));
    var countEl = $('#compile-count');
    countEl.textContent = String(n);
    countEl.classList.toggle('is-empty', n === 0);
    var compileBtn = $('#btn-compile');
    compileBtn.disabled = !!state.compiling;
    compileBtn.setAttribute('aria-busy', String(!!state.compiling));
    $('#btn-compile-label').textContent = state.compiling ? '正在编译…' : '编译计划';
    $('#btn-problems-toggle').setAttribute('aria-expanded', String(!state.bottomCollapsed));
    var railProblems = $('#rail-problems-badge');
    if (railProblems) railProblems.hidden = !(D && D.findings.length);
  }

  function updatePlanCount() {
    var el = $('#plan-count');
    if (!el) return;
    var n = state.plan ? (state.plan.plan.tasks || []).length : 0;
    el.textContent = String(n);
    el.classList.toggle('is-empty', n === 0);
    el.classList.toggle('is-stale', !!state.plan && planIsStale());
    el.title = state.plan ? (planIsStale() ? '构建计划已过期（' + n + ' 个任务），请重新编译' : n + ' 个任务') : '尚未编译';
  }

  // ── render: quality.yaml / assessment.json / prompt views ───────────────────
  function highlightJsonLine(line) {
    var out = '', last = 0, m;
    var re = /("(?:\\.|[^"\\])*")(\s*:)?|(-?\b\d+(?:\.\d+)?(?:[eE][+-]?\d+)?\b)|\b(true|false|null)\b/g;
    while ((m = re.exec(line))) {
      out += esc(line.slice(last, m.index));
      if (m[1]) {
        if (m[2]) out += '<span class="tok-key">' + esc(m[1]) + '</span><span class="tok-punc">' + esc(m[2]) + '</span>';
        else out += '<span class="tok-str">' + esc(m[1]) + '</span>';
      } else if (m[3]) out += '<span class="tok-num">' + esc(m[3]) + '</span>';
      else out += '<span class="tok-lit">' + esc(m[0]) + '</span>';
      last = m.index + m[0].length;
    }
    return out + esc(line.slice(last));
  }
  function yamlCommentIndex(line) {
    var quote = '';
    for (var i = 0; i < line.length; i += 1) {
      var ch = line[i];
      if (quote) { if (ch === quote) quote = ''; continue; }
      if (ch === '"' || ch === "'") { quote = ch; continue; }
      if (ch === '#' && (i === 0 || /\s/.test(line[i - 1]))) return i;
    }
    return -1;
  }
  function highlightYamlValue(v) {
    var out = '', last = 0, m;
    var re = /("(?:\\.|[^"\\])*")|('(?:''|[^'])*')|\b(-?\d+(?:\.\d+)?)\b|\b(true|false|null)\b|([A-Za-z_][\w.\-]*)/g;
    while ((m = re.exec(v))) {
      out += esc(v.slice(last, m.index));
      if (m[1] || m[2]) out += '<span class="tok-str">' + esc(m[0]) + '</span>';
      else if (m[3]) out += '<span class="tok-num">' + esc(m[0]) + '</span>';
      else if (m[4]) out += '<span class="tok-lit">' + esc(m[0]) + '</span>';
      else out += '<span class="tok-str">' + esc(m[0]) + '</span>';
      last = m.index + m[0].length;
    }
    return out + esc(v.slice(last));
  }
  function highlightYamlLine(line) {
    var ci = yamlCommentIndex(line);
    var code = ci >= 0 ? line.slice(0, ci) : line;
    var comment = ci >= 0 ? line.slice(ci) : '';
    var out = '';
    var m = code.match(/^(\s*)(- )?([A-Za-z0-9_.-]+)(:)(.*)$/);
    if (m) {
      out = esc(m[1]) + (m[2] ? '<span class="tok-punc">- </span>' : '') + '<span class="tok-key">' + esc(m[3]) + '</span><span class="tok-punc">:</span>' + highlightYamlValue(m[5]);
    } else {
      var m2 = code.match(/^(\s*)(- )(.*)$/);
      if (m2) out = esc(m2[1]) + '<span class="tok-punc">- </span>' + highlightYamlValue(m2[3]);
      else out = highlightYamlValue(code);
    }
    if (comment) out += '<span class="tok-com">' + esc(comment) + '</span>';
    return out;
  }
  function codeLinesHtml(text, lineHighlighter) {
    var lines = String(text == null ? '' : text).replace(/\r\n/g, '\n').split('\n');
    if (lines.length && lines[lines.length - 1] === '') lines.pop();
    var out = '';
    for (var i = 0; i < lines.length; i += 1) {
      var content = lineHighlighter ? lineHighlighter(lines[i]) : esc(lines[i]);
      out += '<div class="code-line"><span class="ln" aria-hidden="true">' + (i + 1) + '</span><span class="lc">' + content + '</span></div>';
    }
    return '<div class="code-lines" role="presentation">' + out + '</div>';
  }
  function promptLinesHtml(text) {
    var lines = String(text == null ? '' : text).replace(/\r\n/g, '\n').split('\n');
    if (lines.length && lines[lines.length - 1] === '') lines.pop();
    var out = '', inFence = false;
    for (var i = 0; i < lines.length; i += 1) {
      var line = lines[i], content;
      if (/^\s*```/.test(line)) {
        inFence = !inFence;
        content = '<span class="md-fence">' + esc(line) + '</span>';
      } else if (inFence) {
        var m = line.match(/^(\s*\d+\s*\|)(.*)$/);
        content = m ? '<span class="md-lnref">' + esc(m[1]) + '</span><span class="md-code">' + esc(m[2]) + '</span>' : '<span class="md-code">' + esc(line) + '</span>';
      } else if (/^###\s/.test(line)) content = '<span class="md-h3">' + esc(line) + '</span>';
      else if (/^##\s/.test(line)) content = '<span class="md-h2">' + esc(line) + '</span>';
      else if (/^#\s/.test(line)) content = '<span class="md-h1">' + esc(line) + '</span>';
      else if (/^(Mode:|Repo:|Generated:)/.test(line)) content = '<span class="md-soft">' + esc(line) + '</span>';
      else content = esc(line);
      out += '<div class="code-line"><span class="ln" aria-hidden="true">' + (i + 1) + '</span><span class="lc">' + content + '</span></div>';
    }
    return '<div class="code-lines" role="presentation">' + out + '</div>';
  }

  function renderQualityView() {
    var bar = $('#quality-toolbar'), scroll = $('#quality-scroll');
    if (!bar || !scroll) return;
    bar.innerHTML = '<span class="ct-path">.autoatlas/quality.yaml</span><span class="ct-chip">只读</span><span class="ct-chip">' + (state.connection === 'api' ? '来自 /api/state config' : '离线演示数据') + '</span><span class="ct-spacer"></span><button type="button" class="btn btn-sm" data-action="copy-raw" data-copy="quality">' + icon('copy') + '<span>复制</span></button>';
    scroll.innerHTML = codeLinesHtml(D.yamlText, highlightYamlLine);
    scroll.scrollTop = 0;
  }
  function renderAssessmentView() {
    var bar = $('#assessment-toolbar'), scroll = $('#assessment-scroll');
    if (!bar || !scroll) return;
    bar.innerHTML = '<span class="ct-path">.autoatlas/assessment.json</span><span class="ct-chip">只读</span><span class="ct-chip">' + (state.connection === 'api' ? '来自 /api/state assessment' : '离线演示数据') + '</span><span class="ct-spacer"></span><button type="button" class="btn btn-sm" data-action="copy-raw" data-copy="assessment">' + icon('copy') + '<span>复制</span></button>';
    scroll.innerHTML = codeLinesHtml(D.assessmentText, highlightJsonLine);
    scroll.scrollTop = 0;
  }

  function currentPromptTask() {
    if (!state.plan || state.tab.indexOf('prompt:') !== 0) return null;
    var tid = state.tab.slice(7);
    var task = (state.plan.plan.tasks || []).filter(function (x) { return x.id === tid; })[0] || null;
    var prompt = (state.plan.prompts || []).filter(function (p) { return p.id === tid; })[0] || null;
    return { taskId: tid, task: task, prompt: prompt };
  }
  function renderPromptView() {
    var head = $('#prompt-head'), scroll = $('#prompt-scroll');
    if (!head || !scroll) return;
    var cur = currentPromptTask();
    if (!cur || !cur.task) {
      head.innerHTML = '';
      scroll.innerHTML = '<div class="canvas-empty" style="position:static;min-height:320px;background:transparent"><div class="ce-icon">' + icon('sparkle') + '</div><div class="ce-title">这个 Prompt 标签已失效</div><div class="ce-desc">对应的任务不在当前构建计划中，请重新编译后再从「构建计划」中打开任务。</div><div class="ce-actions"><button type="button" class="btn btn-sm" data-action="open-plan">' + icon('sparkle') + '<span>打开构建计划</span></button></div></div>';
      return;
    }
    var t = cur.task;
    var prompt = cur.prompt;
    var text = prompt && typeof prompt.prompt === 'string' ? prompt.prompt : '';
    var stale = planIsStale();
    var source = state.plan.source === 'mock' ? '离线模拟' : '本地引擎';
    var deps = Array.isArray(t.dependsOn) ? t.dependsOn : [];
    var scope = Array.isArray(t.scope) ? t.scope : [];
    var meta = kindChip(t.kind) + '<span class="chip">' + scope.length + ' 个 scope 文件</span>' +
      (deps.length ? deps.map(function (d) { return '<span class="chip dep">依赖 ' + esc(d) + '</span>'; }).join('') : '<span class="chip">无前置依赖</span>') +
      '<span class="chip' + (state.plan.source === 'mock' ? ' is-mock' : '') + '">' + source + '</span>' +
      (stale ? '<span class="chip is-stale">' + icon('warning') + '计划已过期</span>' : '');
    var canRewrite = state.connection === 'api' && !!prompt;
    var rwTitle = state.connection !== 'api' ? '执行改写需要本地引擎（atlas studio）；离线演示模式不可用' : (!prompt ? '需要先编译生成 Prompt' : '用外部 agent 执行当前任务（POST /api/rewrite）');
    head.innerHTML = '<div class="ph-row"><span class="ph-id">' + esc(cur.taskId) + '</span><span class="ph-title" title="' + esc(t.title || '') + '">' + esc(t.title || '') + '</span>' +
      '<span class="ph-actions"><button type="button" class="btn btn-primary btn-sm" data-action="copy-prompt" data-task="' + esc(cur.taskId) + '" ' + (prompt ? '' : 'disabled') + '>' + icon('copy') + '<span>复制 Prompt</span></button>' +
      '<button type="button" class="btn btn-sm ph-run" id="btn-run-rewrite" data-action="open-rewrite" data-task="' + esc(cur.taskId) + '" ' + (canRewrite ? '' : 'disabled ') + 'aria-label="执行改写 ' + esc(cur.taskId) + '" title="' + esc(rwTitle) + '">' + icon('bolt') + '<span>执行改写</span></button></span></div>' +
      '<div class="ph-meta">' + meta + '</div>';
    if (!prompt) {
      scroll.innerHTML = '<div class="canvas-empty" style="position:static;min-height:280px;background:transparent"><div class="ce-icon">' + icon('warning') + '</div><div class="ce-title">服务端没有返回这个任务的 Prompt</div><div class="ce-desc">任务已生成，但 prompts 数组中没有 id 为 ' + esc(cur.taskId) + ' 的条目。请重新编译，或检查 /api/compile 的响应。</div></div>';
      scroll.scrollTop = 0;
      return;
    }
    if (stale && state.plan.source === 'api') {
      // keep chips in the header; body intentionally stays as compiled
    }
    scroll.innerHTML = promptLinesHtml(text || '(empty prompt)');
    scroll.scrollTop = 0;
  }

  function syncActiveView() {
    var arch = $('#view-architecture'), quality = $('#view-quality'), assessment = $('#view-assessment'), prompt = $('#view-prompt'), file = $('#view-file');
    if (!arch) return;
    var isArch = state.tab === 'architecture';
    var isFile = state.tab.indexOf('file:') === 0;
    // task-27: switching away from the file tab (or to another file) clears/closes the find bar.
    var findFileNow = isFile ? state.tab.slice(5) : '';
    if (findState.open && (!isFile || findState.path !== findFileNow)) closeFindBar({ focusEditor: false, clearQuery: true });
    var key = state.tab + '|' + (state.tab.indexOf('prompt:') === 0 && state.plan ? state.plan.signature + '|' + state.plan.at : '');
    if (isFile) {
      var fdoc = state.fileDocs.get(state.tab.slice(5));
      key = state.tab + '|' + (fdoc ? fdoc.status + '|' + fdoc.rev : 'none');
    }
    // remember cursor / scroll of the currently mounted textarea before any view switch or DOM replacement
    stashFileEditorState();
    if (arch) arch.hidden = !isArch;
    if (quality) quality.hidden = state.tab !== 'quality';
    if (assessment) assessment.hidden = state.tab !== 'assessment';
    if (prompt) prompt.hidden = state.tab.indexOf('prompt:') !== 0;
    if (file) file.hidden = !isFile;
    if (state.tab !== 'architecture' && key !== state._viewKey) {
      if (state.tab === 'quality') renderQualityView();
      else if (state.tab === 'assessment') renderAssessmentView();
      else if (state.tab.indexOf('prompt:') === 0) renderPromptView();
      else if (isFile) renderFileView();
    }
    state._viewKey = key;
  }

  // ── edges: routing + SVG ────────────────────────────────────────────────────
  function arrows() {
    return '<marker id="mkU-grey" viewBox="0 0 8 8" refX="6.6" refY="4" markerWidth="7" markerHeight="7" orient="auto" markerUnits="userSpaceOnUse"><path d="M0.8 1 L7 4 L0.8 7 Z" fill="#6a7078"/></marker>' +
      '<marker id="mkU-red" viewBox="0 0 8 8" refX="6.6" refY="4" markerWidth="7" markerHeight="7" orient="auto" markerUnits="userSpaceOnUse"><path d="M0.8 1 L7 4 L0.8 7 Z" fill="#d75a65"/></marker>' +
      '<marker id="mkO-red" viewBox="0 0 8 8" refX="6.6" refY="4" markerWidth="7" markerHeight="7" orient="auto" markerUnits="userSpaceOnUse"><path d="M0.8 1 L7 4 L0.8 7 Z" fill="#ff7d89"/></marker>' +
      '<marker id="mkO-green" viewBox="0 0 8 8" refX="6.6" refY="4" markerWidth="7" markerHeight="7" orient="auto" markerUnits="userSpaceOnUse"><path d="M0.8 1 L7 4 L0.8 7 Z" fill="#6fcf78"/></marker>';
  }
  function tagWidth(text) {
    var w = 0;
    Array.from(String(text)).forEach(function (ch) { w += ch.charCodeAt(0) > 0x2e7f ? 9.4 : 5.6; });
    return Math.max(22, Math.round(w + 11));
  }
  function tagSvg(text, lx, ly, cls, key, always) {
    var w = tagWidth(text), h = 15;
    var klass = 'e-tag ' + cls + (always ? ' is-always' : '');
    return '<g class="' + klass + '" data-key="' + esc(key) + '" transform="translate(' + (lx - w / 2).toFixed(1) + ',' + (ly - h / 2).toFixed(1) + ')">' +
      '<rect x="0" y="0" width="' + w + '" height="' + h + '" rx="4"/>' +
      '<text x="' + (w / 2).toFixed(1) + '" y="' + (h / 2 + 0.4).toFixed(1) + '" text-anchor="middle" dominant-baseline="central">' + esc(text) + '</text></g>';
  }

  function drawEdges() {
    var stage = $('#atlas-stage'), under = $('#edge-under'), over = $('#edge-over'), grid = $('#zone-grid');
    if (!D || !stage || !under || !over || !grid) return;
    hideEdgeTip();
    hoverEdgeKey = null;
    geomByKey = new Map();
    if (!stage.offsetWidth) { under.innerHTML = ''; over.innerHTML = ''; return; }

    var sr = stage.getBoundingClientRect();
    var rects = new Map();
    $$('.module-card[data-module]', grid).forEach(function (card) {
      var r = card.getBoundingClientRect();
      if (r.width === 0 && r.height === 0) return;
      rects.set(card.dataset.module, {
        left: r.left - sr.left, right: r.right - sr.left, top: r.top - sr.top, bottom: r.bottom - sr.top,
        w: r.width, h: r.height, cx: (r.left + r.right) / 2 - sr.left, cy: (r.top + r.bottom) / 2 - sr.top
      });
    });
    var zoneRects = $$('.zone', grid).map(function (z) {
      var r = z.getBoundingClientRect();
      return { left: r.left - sr.left, right: r.right - sr.left, top: r.top - sr.top, bottom: r.bottom - sr.top };
    });
    var modZone = new Map();
    var posInZone = new Map();
    D.zones.forEach(function (z, zi) {
      z.modules.forEach(function (m, mi) { modZone.set(m.path, zi); posInZone.set(m.path, mi); });
    });

    var query = state.filter.trim().toLowerCase();
    var matches = modulesForQuery(query);
    var pendOps = state.ops.filter(function (o) { return o.type === 'forbidEdge' || o.type === 'allowEdge'; });
    var pendByPair = new Map();
    pendOps.forEach(function (o) { var pk = pairKey(o.from, o.to); if (!pendByPair.has(pk)) pendByPair.set(pk, []); pendByPair.get(pk).push(o); });

    // route specs: aggregated current edges first, then pending-only edges
    var specs = [];
    D.edges.forEach(function (e, i) {
      specs.push({ key: 'b' + i, pk: pairKey(e.from, e.to), from: e.from, to: e.to, edge: e, pending: pendByPair.get(pairKey(e.from, e.to)) || [], pseudo: false });
    });
    var pseudoN = 0;
    pendOps.forEach(function (o) {
      var pk = pairKey(o.from, o.to);
      if (D.edgeMap.has(pk)) return;
      specs.push({ key: 'p' + (pseudoN++), pk: pk, from: o.from, to: o.to, edge: null, pending: pendByPair.get(pk) || [], pseudo: true });
    });

    // compute y anchors; same-zone routes go through side rails, cross-zone via a high curve
    var same = [], cross = [];
    specs.forEach(function (r) {
      var a = rects.get(r.from), b = rects.get(r.to);
      if (!a || !b) { r.geom = null; return; }
      var za = modZone.get(r.from), zb = modZone.get(r.to);
      if (za === undefined || zb === undefined) { r.geom = null; return; }
      if (za === zb) {
        var ia = posInZone.get(r.from), ib = posInZone.get(r.to);
        var down = ib > ia;
        r.za = za; r.zb = zb;
        r.sy = a.top + a.h * (down ? 0.64 : 0.36);
        r.ty = b.top + b.h * (down ? 0.36 : 0.64);
        r.preferred = down ? 'right' : 'left';
        r.span = Math.abs(r.ty - r.sy);
        same.push(r);
      } else {
        r.za = za; r.zb = zb;
        var aRight = zb > za;
        r.sx = aRight ? a.right : a.left;
        r.tx = aRight ? b.left : b.right;
        r.sy = a.cy;
        r.ty = b.cy;
        cross.push(r);
      }
    });

    // lanes: try preferred side first (inner zones: 2 lanes, outer sides: 3 lanes)
    var laneOcc = new Map();
    function tryLane(za, side, lo, hi) {
      var outer = (side === 'left' && za === 0) || (side === 'right' && za === D.zones.length - 1);
      var maxLanes = outer ? 3 : 2;
      var key = za + ':' + side;
      if (!laneOcc.has(key)) laneOcc.set(key, []);
      var lanes = laneOcc.get(key);
      for (var l = 0; l < maxLanes; l += 1) {
        if (!lanes[l]) lanes[l] = [];
        var free = !lanes[l].some(function (iv) { return lo < iv[1] && hi > iv[0]; });
        if (free) { lanes[l].push([lo, hi]); return l; }
      }
      return -1;
    }
    function forceLane(za, side, lo, hi) {
      var outer = (side === 'left' && za === 0) || (side === 'right' && za === D.zones.length - 1);
      var maxLanes = outer ? 3 : 2;
      var key = za + ':' + side;
      if (!laneOcc.has(key)) laneOcc.set(key, []);
      var lanes = laneOcc.get(key);
      var bestL = 0, bestOverlap = Infinity;
      for (var l = 0; l < maxLanes; l += 1) {
        if (!lanes[l]) lanes[l] = [];
        var overlap = 0;
        lanes[l].forEach(function (iv) { if (lo < iv[1] && hi > iv[0]) overlap += Math.min(hi, iv[1]) - Math.max(lo, iv[0]); });
        if (overlap < bestOverlap) { bestOverlap = overlap; bestL = l; }
      }
      lanes[bestL].push([lo, hi]);
      return bestL;
    }
    same.sort(function (a, b) { return a.span - b.span || byString(a.key, b.key); });
    same.forEach(function (r) {
      var lo = Math.min(r.sy, r.ty) - 6, hi = Math.max(r.sy, r.ty) + 6;
      var sides = [r.preferred, r.preferred === 'right' ? 'left' : 'right'];
      var assigned = null;
      for (var i = 0; i < sides.length && assigned === null; i += 1) {
        var lane = tryLane(r.za, sides[i], lo, hi);
        if (lane >= 0) assigned = { side: sides[i], lane: lane };
      }
      if (assigned === null) {
        var side = r.preferred;
        assigned = { side: side, lane: forceLane(r.za, side, lo, hi) };
      }
      r.side = assigned.side;
      r.lane = assigned.lane;
    });

    // build `d` strings + label anchors
    specs.forEach(function (r) {
      if (r.key == null) return;
      var a = rects.get(r.from), b = rects.get(r.to);
      if (!a || !b) { r.geom = null; return; }
      if (r.side) {
        var zr = zoneRects[r.za];
        if (!zr) { r.geom = null; return; }
        var sideRight = r.side === 'right';
        var outer = (r.side === 'left' && r.za === 0) || (r.side === 'right' && r.za === D.zones.length - 1);
        var off = outer ? 6 + r.lane * 6 : 5 + r.lane * 5;
        var railX = sideRight ? zr.right + off : zr.left - off;
        var x0 = sideRight ? a.right : a.left;
        var x1 = sideRight ? b.right : b.left;
        var dir = (r.ty >= r.sy) ? 1 : -1;
        var dist = Math.abs(x0 - railX);
        var rr = Math.max(1.5, Math.min(4.5, dist - 1.5));
        var d;
        if (sideRight) {
          d = 'M ' + x0.toFixed(1) + ' ' + r.sy.toFixed(1) + ' L ' + (railX - rr).toFixed(1) + ' ' + r.sy.toFixed(1) +
            ' Q ' + railX.toFixed(1) + ' ' + r.sy.toFixed(1) + ' ' + railX.toFixed(1) + ' ' + (r.sy + dir * rr).toFixed(1) +
            ' L ' + railX.toFixed(1) + ' ' + (r.ty - dir * rr).toFixed(1) +
            ' Q ' + railX.toFixed(1) + ' ' + r.ty.toFixed(1) + ' ' + (railX - rr).toFixed(1) + ' ' + r.ty.toFixed(1) +
            ' L ' + x1.toFixed(1) + ' ' + r.ty.toFixed(1);
        } else {
          d = 'M ' + x0.toFixed(1) + ' ' + r.sy.toFixed(1) + ' L ' + (railX + rr).toFixed(1) + ' ' + r.sy.toFixed(1) +
            ' Q ' + railX.toFixed(1) + ' ' + r.sy.toFixed(1) + ' ' + railX.toFixed(1) + ' ' + (r.sy + dir * rr).toFixed(1) +
            ' L ' + railX.toFixed(1) + ' ' + (r.ty - dir * rr).toFixed(1) +
            ' Q ' + railX.toFixed(1) + ' ' + r.ty.toFixed(1) + ' ' + (railX + rr).toFixed(1) + ' ' + r.ty.toFixed(1) +
            ' L ' + x1.toFixed(1) + ' ' + r.ty.toFixed(1);
        }
        r.geom = { d: d, lx: railX, ly: (r.sy + r.ty) / 2 };
      } else {
        var dx = Math.max(34, Math.abs(r.tx - r.sx) * 0.36);
        var dirx = r.tx >= r.sx ? 1 : -1;
        var c1 = r.sx + dirx * dx, c2 = r.tx - dirx * dx;
        var d2 = 'M ' + r.sx.toFixed(1) + ' ' + r.sy.toFixed(1) + ' C ' + c1.toFixed(1) + ' ' + r.sy.toFixed(1) + ' ' + c2.toFixed(1) + ' ' + r.ty.toFixed(1) + ' ' + r.tx.toFixed(1) + ' ' + r.ty.toFixed(1);
        r.geom = { d: d2, lx: (r.sx + r.tx) / 2, ly: (r.sy + r.ty) / 2 };
      }
      if (r.geom) geomByKey.set(r.key, r);
    });

    var sel = state.selected;
    var underHtml = '<defs>' + arrows() + '</defs>';
    var overHtml = '<defs>' + arrows() + '</defs>';
    var hitHtml = '', tagHtml = '', pendHtml = '';

    specs.forEach(function (r) {
      if (!r.geom) return;
      var related = !!sel && (r.from === sel || r.to === sel);
      var pending = r.pending || [];
      if (r.edge) {
        var e = r.edge;
        var kind = e.kind === 'boundary' ? 'boundary' : e.kind === 'cycle' ? 'cycle' : 'normal';
        var marker = kind === 'normal' ? 'mkU-grey' : 'mkU-red';
        underHtml += '<path class="e-path k-' + kind + (related ? ' is-related' : '') + '" data-key="' + r.key + '" d="' + r.geom.d + '" marker-end="url(#' + marker + ')"/>';
        if (!pending.length) {
          var txt = kind === 'cycle' ? '循环' : kind === 'boundary' ? '边界' : (e.count + ' 引用');
          tagHtml += tagSvg(txt, r.geom.lx, r.geom.ly, 'k-' + kind + (related ? ' is-related' : '') + (e.count > 1 ? ' is-always' : ''), r.key, false);
        }
      }
      hitHtml += '<path class="e-hit" data-key="' + r.key + '" d="' + r.geom.d + '"/>';
      if (pending.length) {
        var pk2 = pending[0].type === 'forbidEdge' ? 'forbid' : 'allow';
        var pmarker = pk2 === 'forbid' ? 'mkO-red' : 'mkO-green';
        pendHtml += '<g class="e-pend k-' + pk2 + '">' +
          '<path class="p-path" data-key="' + r.key + '" d="' + r.geom.d + '" marker-end="url(#' + pmarker + ')"/>' +
          tagSvg(pk2 === 'forbid' ? '禁止' : '允许', r.geom.lx, r.geom.ly, 'p-tag k-' + pk2 + (related ? ' is-related' : ''), r.key, true) +
          '</g>';
      }
    });

    under.innerHTML = underHtml;
    over.innerHTML = overHtml + hitHtml + tagHtml + pendHtml;

    under.classList.toggle('has-sel', !!sel);
    under.classList.toggle('has-filter', !!query);
    under.classList.toggle('has-hover', false);
    over.classList.toggle('has-hover', false);
  }

  function scheduleEdges() {
    if (typeof requestAnimationFrame === 'function') {
      requestAnimationFrame(function () { if (D) drawEdges(); });
    }
  }

  // ── edge hover tooltip ──────────────────────────────────────────────────────
  function hideEdgeTip() {
    var tip = $('#edge-tip');
    if (tip && !tip.hidden) tip.hidden = true;
    hoverEdgeKey = null;
  }
  function edgeTipHtml(route) {
    var e = route.edge;
    var pending = route.pending || [];
    var kind = e ? (e.kind === 'boundary' ? 'boundary' : e.kind === 'cycle' ? 'cycle' : 'normal') : 'normal';
    var badge = e ? '<span class="et-badge k-' + kind + '">' + (kind === 'cycle' ? '循环依赖' : kind === 'boundary' ? '边界违规' : '依赖') + '</span>' : '';
    var html = '<div class="et-title"><span>' + esc(route.from) + '</span><span class="arrow">→</span><span>' + esc(route.to) + '</span>' + badge + '</div>';
    var sub = [];
    sub.push(e ? (e.count + ' 个 import 引用') : '当前没有 import 依赖');
    if (e && kind === 'cycle') sub.push('参与 cycles 阻断门禁');
    if (e && kind === 'boundary') sub.push('违反 boundary 规则（block）');
    if (pending.length) sub.push(pending.map(function (o) { return o.type === 'forbidEdge' ? '待确认：禁止' : '待确认：允许'; }).join(' / '));
    html += '<div class="et-sub">' + esc(sub.join(' · ')) + '</div>';
    if (e && e.details && e.details.length) {
      html += '<ul class="et-details">' + e.details.slice(0, 4).map(function (d) {
        return '<li><code>' + esc(d.specifier) + '</code><span class="arrow">·</span><span>' + esc(d.fromFile) + ':' + (Number(d.line) || 0) + '</span></li>';
      }).join('') + (e.details.length > 4 ? '<li>… 另有 ' + (e.details.length - 4) + ' 处引用</li>' : '') + '</ul>';
    }
    html += '<div class="et-hint">点击选中来源模块 · 右键可禁止 / 允许此依赖</div>';
    return html;
  }
  function positionEdgeTip(e) {
    var tip = $('#edge-tip');
    if (!tip || tip.hidden) return;
    var w = tip.offsetWidth, h = tip.offsetHeight;
    var x = e.clientX + 16, y = e.clientY + 16;
    if (x + w > window.innerWidth - 8) x = e.clientX - w - 14;
    if (y + h > window.innerHeight - 8) y = e.clientY - h - 14;
    tip.style.left = Math.max(8, x) + 'px';
    tip.style.top = Math.max(8, y) + 'px';
  }
  function enterEdge(key, e) {
    var route = geomByKey.get(key);
    if (!route) return;
    hoverEdgeKey = key;
    $$('#edge-under [data-key], #edge-over [data-key]').forEach(function (el) {
      if (el.classList.contains('e-hit')) return;
      var match = el.getAttribute('data-key') === key;
      if (el.classList.contains('e-path')) {
        el.classList.toggle('is-hover', match);
        el.classList.toggle('is-dim', !match);
      } else if (el.classList.contains('e-tag') && !el.classList.contains('p-tag')) {
        el.classList.toggle('is-hover', match);
        el.classList.toggle('is-dim', !match);
      }
    });
    $$('.module-card[data-module]').forEach(function (c) {
      c.classList.toggle('is-edge-end', c.dataset.module === route.from || c.dataset.module === route.to);
    });
    var tip = $('#edge-tip');
    if (tip) {
      tip.innerHTML = edgeTipHtml(route);
      tip.hidden = false;
      positionEdgeTip(e);
    }
  }
  function leaveEdge() {
    if (hoverEdgeKey === null) return;
    hoverEdgeKey = null;
    $$('#edge-under [data-key], #edge-over [data-key]').forEach(function (el) {
      el.classList.remove('is-hover', 'is-dim');
    });
    $$('.module-card.is-edge-end').forEach(function (c) { c.classList.remove('is-edge-end'); });
    hideEdgeTip();
  }

  // ── popups: app menus + context menus ───────────────────────────────────────
  var popupItems = {};
  var popupTrigger = null;
  function closePopups() {
    ['#menu-popup', '#context-menu'].forEach(function (sel) {
      var el = $(sel);
      if (el && !el.hidden) { el.hidden = true; el.innerHTML = ''; }
    });
    $$('.menu-trigger, #project-widget').forEach(function (el) { el.setAttribute('aria-expanded', 'false'); });
    popupTrigger = null;
  }
  function menuHtml(items) {
    return items.map(function (it, i) {
      if (it.sep) return '<div class="menu-sep" role="separator"></div>';
      if (it.caption) return '<div class="menu-caption' + (it.bottom ? ' is-bottom' : '') + '">' + esc(it.caption) + '</div>';
      var checkable = it.checked !== undefined;
      return '<button type="button" class="menu-row" role="' + (checkable ? 'menuitemcheckbox' : 'menuitem') + '" ' + (checkable ? 'aria-checked="' + (it.checked ? 'true' : 'false') + '" ' : '') + (it.disabled ? 'disabled ' : '') + 'data-mi="' + i + '">' +
        '<span class="menu-ico">' + (it.checked ? icon('check') : it.icon ? icon(it.icon) : '') + '</span>' +
        '<span class="menu-label">' + esc(it.label) + '</span>' + (it.hint ? '<span class="menu-kbd">' + esc(it.hint) + '</span>' : '') + '</button>';
    }).join('');
  }
  function focusFirstMenuRow(menu) {
    if (!menu) return;
    var first = menu.querySelector('.menu-row:not(:disabled)');
    if (first) { try { first.focus({ preventScroll: true }); } catch (e) { try { first.focus(); } catch (e2) {} } }
  }
  function openContextMenu(x, y, items) {
    var prevFocus = document.activeElement;
    if (prevFocus && prevFocus.closest && prevFocus.closest('.menu-popup, #context-menu')) prevFocus = null;
    closePopups();
    hideEdgeTip();
    var menu = $('#context-menu');
    if (!menu) return;
    popupItems['context-menu'] = items;
    menu.innerHTML = menuHtml(items);
    menu.hidden = false;
    popupTrigger = prevFocus && prevFocus.focus ? prevFocus : null; // Escape / close restores the pointer's origin
    var w = menu.offsetWidth, h = menu.offsetHeight;
    menu.style.left = clamp(x, 6, Math.max(6, window.innerWidth - w - 6)) + 'px';
    menu.style.top = clamp(y, 6, Math.max(6, window.innerHeight - h - 6)) + 'px';
    focusFirstMenuRow(menu);
  }
  function buildAppMenu(kind) {
    var n = state.ops.length;
    var fileDocForSave = activeFileDoc();
    var editorReady = !!(fileDocForSave && fileDocForSave.status === 'ready' && $('#file-textarea'));
    var closable = state.tab.indexOf('file:') === 0 || state.tab.indexOf('prompt:') === 0;
    if (kind === 'file') {
      return [
        { label: '快速打开文件…', icon: 'goto-file', hint: 'Ctrl+P', run: openQuickOpen },
        { label: '保存当前文件', icon: 'save', hint: 'Ctrl+S', disabled: !editorReady, run: function () { if (state.tab.indexOf('file:') === 0) saveFileDoc(state.tab.slice(5)); } },
        { label: '关闭当前标签', icon: 'x', disabled: !closable, run: closeActiveTab },
        { sep: true },
        { label: '重新载入状态', icon: 'refresh', run: function () { loadState(true); } },
        { label: '导出 Studio 快照…', icon: 'download', run: exportSnapshot },
        { sep: true },
        { label: '打开操作指南', icon: 'help', run: openHelp },
        { caption: 'repo · ' + state.repo, bottom: true }
      ];
    }
    if (kind === 'edit') {
      return [
        { label: '撤销编辑器输入', icon: 'undo', hint: 'Ctrl+Z', disabled: !editorReady, run: function () { runEditorHistory('undo'); } },
        { label: '重做编辑器输入', icon: 'refresh', hint: 'Ctrl+Shift+Z', disabled: !editorReady, run: function () { runEditorHistory('redo'); } },
        { sep: true },
        { label: '撤销最后一笔待确认变更', icon: 'undo', hint: 'Ctrl+Z', disabled: !n, run: undoOp },
        { label: '清空待确认变更', icon: 'trash', disabled: !n, run: clearOps },
        { sep: true },
        { label: '复制待确认 Ops JSON', icon: 'copy', disabled: !n, run: function () { copyText(JSON.stringify(state.ops, null, 2) + '\n', '已复制 ' + n + ' 项待确认 Ops JSON'); } }
      ];
    }
    if (kind === 'view') {
      return [
        { label: 'Project 工具窗', icon: 'folder', checked: state.projectOpen, hint: 'Alt+1', run: toggleProject },
        { label: 'Atlas 助手（右侧面板）', icon: 'sparkle', checked: state.rightOpen, hint: 'Alt+3', run: toggleRightPanel },
        { label: 'Problems 面板', icon: 'warning', checked: !state.bottomCollapsed, hint: 'Alt+2', run: toggleProblems },
        { sep: true },
        { label: 'Architecture.atlas', icon: 'map', checked: state.tab === 'architecture', run: function () { setTab('architecture'); } },
        { label: 'quality.yaml', icon: 'code', checked: state.tab === 'quality', run: function () { setTab('quality'); } },
        { label: 'assessment.json', icon: 'file', checked: state.tab === 'assessment', run: function () { setTab('assessment'); } },
        { sep: true },
        { label: '折叠全部目录', icon: 'collapse', run: collapseAllTree },
        { label: '展开全部目录', icon: 'chevrons-down', run: expandAllTree },
        { sep: true },
        { label: '重置面板宽度', icon: 'refresh', run: function () { resetPanelWidths(); } },
        { label: '重置浮窗位置', icon: 'restore', run: resetAllFloating }
      ];
    }
    if (kind === 'build') {
      var cur = currentPromptTask();
      var canRewriteFromMenu = state.connection === 'api' && !!(cur && cur.prompt);
      return [
        { label: state.compiling ? '正在编译…' : '编译计划', icon: 'play', hint: 'Ctrl+Enter', disabled: state.compiling, run: compile },
        { label: '显示构建计划', icon: 'sparkle', run: openPlanTab },
        { sep: true },
        { label: '复制当前 Prompt', icon: 'copy', disabled: !(cur && cur.prompt), run: function () { if (cur) copyPrompt(cur.taskId); } },
        { label: '执行改写…', icon: 'bolt', hint: canRewriteFromMenu ? '' : (state.connection !== 'api' ? '需本地引擎' : '先打开 Prompt'), disabled: !canRewriteFromMenu, run: function () { openRewriteDialog(); } }
      ];
    }
    if (kind === 'window') {
      return [
        { label: '最小化', icon: 'minus', run: minimizeTauriWindow },
        { label: tauriIsMaximized ? '还原窗口' : '最大化窗口', icon: tauriIsMaximized ? 'restore' : 'square', run: toggleWindowMaximize },
        { sep: true },
        { label: '关闭窗口', icon: 'x', run: closeTauriWindow },
        { sep: true },
        { caption: 'Tauri 桌面窗口 · 仅桌面版' }
      ];
    }
    if (kind === 'help') {
      return [
        { label: '快捷键与操作指南', icon: 'help', run: openHelp },
        { label: '关于 AutoAtlas Studio…', icon: 'info', run: openAboutFromMenu },
        { sep: true },
        { caption: 'AutoAtlas Studio v' + STUDIO_VERSION + ' · 本地优先' },
        { caption: 'JetBrains New UI 风格 · 零外部依赖' }
      ];
    }
    if (kind === 'project') {
      return [
        { label: '重新载入项目状态', icon: 'refresh', run: function () { loadState(true); } },
        { label: '打开构建计划', icon: 'sparkle', run: openPlanTab },
        { sep: true },
        { caption: 'repo · ' + state.repo, bottom: true },
        { caption: state.connection === 'api' ? '连接：本地引擎 /api/state' : '连接：离线演示 demo-state.js' }
      ];
    }
    return [];
  }
  function openAppMenu(trigger) {
    var kind = trigger.id === 'project-widget' ? 'project' : trigger.dataset.menu;
    var menu = $('#menu-popup');
    if (!menu) return;
    var isOpen = !menu.hidden && popupTrigger === trigger;
    closePopups();
    hideEdgeTip();
    if (isOpen) return;
    var items = buildAppMenu(kind);
    popupItems['menu-popup'] = items;
    menu.innerHTML = menuHtml(items);
    // (popupItems keys mirror element ids without the leading '#')
    menu.hidden = false;
    trigger.setAttribute('aria-expanded', 'true');
    popupTrigger = trigger;
    var r = trigger.getBoundingClientRect();
    var w = menu.offsetWidth, h = menu.offsetHeight;
    menu.style.left = clamp(r.left, 6, Math.max(6, window.innerWidth - w - 6)) + 'px';
    menu.style.top = clamp(r.bottom + 3, 6, Math.max(6, window.innerHeight - h - 6)) + 'px';
    focusFirstMenuRow(menu);
  }

  function openModuleMenu(x, y, path) {
    var ops = analyzeOps();
    var locked = ops.locks.has(path);
    var expanded = state.expanded.has(path);
    var selCount = state.extractSel.size;
    openContextMenu(x, y, [
      { label: '禁止依赖 → 点击目标模块', icon: 'ban', run: function () { armEdgeMode('forbid', path); } },
      { label: '允许依赖 → 点击目标模块', icon: 'arrow-right', run: function () { armEdgeMode('allow', path); } },
      { sep: true },
      { label: '重命名模块…', icon: 'pencil', hint: 'F2', run: function () { state.selected = path; state.focusFinding = null; state.activeFile = null; renderAll(); openRenameDialog(path); } },
      { label: locked ? '解除契约锁定' : '锁定公共契约', icon: locked ? 'unlock' : 'lock', run: function () { toggleLockFor(path); } },
      { label: expanded ? '收起文件' : '展开文件', icon: 'chevron-right', run: function () { toggleExpand(path); } },
      { sep: true },
      { label: selCount ? '提取所选 ' + selCount + ' 个文件为新模块…' : '提取所选文件…（先勾选文件）', icon: 'extract', disabled: !selCount, run: function () { state.selected = path; state.focusFinding = null; state.activeFile = null; renderAll(); openExtractDialog(); } }
    ]);
  }
  function openFileMenu(x, y, file, fromModule) {
    var checked = state.extractSel.has(file);
    openContextMenu(x, y, [
      { label: '移入其他模块…', icon: 'arrow-right', run: function () { armMoveMode(file); } },
      { label: checked ? '取消勾选（不用于提取）' : '勾选用于提取', icon: checked ? 'x' : 'check', run: function () { toggleFileCheck(file, !checked); } },
      { sep: true },
      { label: '复制文件路径', icon: 'copy', run: function () { copyText(file, '已复制文件路径'); } },
      { caption: '当前模块 · ' + fromModule }
    ]);
  }
  function openEdgeMenu(x, y, from, to) {
    openContextMenu(x, y, [
      { label: '禁止此依赖 (forbidEdge)', icon: 'ban', run: function () { if (addEdgeOp('forbid', from, to)) { state.rightTab = 'inspector'; state.rightOpen = true; } renderAll(); } },
      { label: '允许此依赖 (allowEdge)', icon: 'arrow-right', run: function () { if (addEdgeOp('allow', from, to)) { state.rightTab = 'inspector'; state.rightOpen = true; } renderAll(); } },
      { sep: true },
      { label: '选中来源模块', icon: 'cube', run: function () { selectModule(from); } },
      { label: '选中目标模块', icon: 'cube', run: function () { selectModule(to); } }
    ]);
  }
  function openGhostMenu(x, y, modulePath) {
    openContextMenu(x, y, [
      { label: '移除这个待提取模块操作', icon: 'trash', run: function () {
        state.ops = state.ops.filter(function (op) { return !(op.type === 'extractModule' && op.module === modulePath); });
        showToast('已移除待提取模块：' + modulePath, 'info');
        renderAll();
      } },
      { caption: '待提取的新模块 · 还没有对应源码任务' }
    ]);
  }

  // ── actions (data-action) ────────────────────────────────────────────────────
  function copyPrompt(taskId) {
    if (!state.plan) { showToast('还没有编译计划，无法复制 Prompt。', 'warn'); return; }
    var p = (state.plan.prompts || []).filter(function (x) { return x.id === taskId; })[0];
    if (!p || typeof p.prompt !== 'string') { showToast('没有找到 ' + taskId + ' 的 Prompt。', 'error'); return; }
    copyText(p.prompt, '已复制 ' + taskId + ' 的 Prompt（' + p.prompt.length + ' 字符）');
  }
  function copyRawFor(kind) {
    if (kind === 'quality') copyText(D.yamlText, '已复制 quality.yaml 视图内容');
    else if (kind === 'assessment') copyText(D.assessmentText, '已复制 assessment.json');
    else if (kind === 'prompt') { var cur = currentPromptTask(); if (cur && cur.prompt) copyPrompt(cur.taskId); }
  }
  function exportSnapshot() {
    var snap = {
      schema: 'autoatlas-studio-snapshot/1',
      exportedAt: new Date().toISOString(),
      connection: state.connection,
      repo: state.repo,
      ops: state.ops,
      plan: state.plan ? state.plan.plan : null,
      prompts: state.plan ? state.plan.prompts : [],
      planSource: state.plan ? state.plan.source : null,
      planStale: state.plan ? planIsStale() : null
    };
    try {
      var blob = new Blob([JSON.stringify(snap, null, 2) + '\n'], { type: 'application/json' });
      var url = URL.createObjectURL(blob);
      var a = document.createElement('a');
      a.href = url;
      a.download = String(state.repo || 'repo').replace(/[^A-Za-z0-9_.-]+/g, '-') + '-studio-snapshot.json';
      document.body.appendChild(a);
      a.click();
      setTimeout(function () { a.remove(); URL.revokeObjectURL(url); }, 400);
      showToast('已生成 Studio 快照（' + state.ops.length + ' 项待确认变更' + (state.plan ? ' + 最近一次计划' : '') + '）。', 'success');
    } catch (e) {
      showToast('导出快照失败：' + (e && e.message ? e.message : e), 'error');
    }
  }
  function handleAction(name, el) {
    switch (name) {
      case 'compile': compile(); break;
      case 'reload': loadState(true); break;
      case 'clear-filter': clearFilter(); break;
      case 'copy-prompt': copyPrompt(el.dataset.task); break;
      case 'copy-raw': copyRawFor(el.dataset.copy); break;
      case 'copy-path': copyText(el.dataset.path || '', '已复制模块路径'); break;
      case 'arm': armEdgeMode(el.dataset.kind); break;
      case 'open-rename': openRenameDialog(); break;
      case 'open-extract': openExtractDialog(); break;
      case 'toggle-lock': toggleLockFor(state.selected); break;
      case 'extract-clear': state.extractSel.clear(); renderAll(); break;
      case 'undo': undoOp(); break;
      case 'clear-ops': clearOps(); break;
      case 'cancel-mode': cancelMode(); break;
      case 'remove-op': removeOpAt(Number(el.dataset.index)); break;
      case 'open-prompt': openPrompt(el.dataset.task); break;
      case 'quick-select': selectModule(el.dataset.module); break;
      case 'open-plan': openPlanTab(); break;
      case 'open-file': openFileTab(el.dataset.file); break;
      case 'save-file': saveFileDoc(el.dataset.path || (state.tab.indexOf('file:') === 0 ? state.tab.slice(5) : '')); break;
      case 'retry-load-file': {
        var rdoc = state.fileDocs.get(el.dataset.path);
        if (rdoc) { if (state.connection === 'api') loadFileDoc(rdoc); else { markDocOffline(rdoc); renderAll(); } }
        break;
      }
      case 'reveal-module': revealModuleForFile(el.dataset.path); break;
      case 'show-architecture': setTab('architecture'); break;
      case 'force-close-file': closeFileTabNow(el.dataset.path); break;
      case 'open-rewrite': openRewriteDialog(); break;
      case 'rewrite-reload': reloadAfterRewrite(); break;
      case 'copy-run-dir': copyText(el.dataset.path || '', '已复制运行目录路径'); break;
      case 'file-history': openHistoryDialog(el.dataset.path || (state.tab.indexOf('file:') === 0 ? state.tab.slice(5) : '')); break;
      case 'file-find': openFindBar('find'); break;
      case 'evidence-toggle': if (el && el.dataset.evKey) { toggleEvidenceKey(el.dataset.evKey); renderInspector(); } break;
      case 'evidence-expand-all': {
        var evIdxAll = getEvidenceIndex();
        var evMod = state.selected && D ? D.moduleByPath.get(state.selected) : null;
        if (evIdxAll && evMod) matchEvidenceModule(evMod).findings.forEach(function (fn) { evidenceUi.expanded.add('finding:' + fn.id); });
        renderInspector(); break;
      }
      case 'evidence-collapse-all': evidenceUi.expanded.clear(); renderInspector(); break;
      case 'evidence-reload': reloadEvidenceAndRuns({ successToast: true }); break;
      case 'review-pick-state': pickReviewState(el && el.dataset ? el.dataset.reviewState : ''); break;
      case 'review-save': saveReviewForSelected(); break;
      case 'auto-preview': autoPreview({ manual: true }); break;
      case 'auto-save': autoSaveDraft(); break;
      case 'auto-apply': autoApplyDraft(); break;
      case 'auto-run': autoRunRewrite(); break;
      case 'auto-copy-hash': if (autoUi.draft) copyText(autoUi.draft.hash, '已复制完整草稿 hash'); break;
      case 'auto-open-step': autoSetOpenStep(el && el.dataset ? Number(el.dataset.step) : 0, !!(el && el.dataset && el.dataset.force === '1')); break;
      default: break;
    }
  }

  // ── main render ─────────────────────────────────────────────────────────────
  function renderAll() {
    if (!D) return;
    applyChromeState();
    renderToolbarContext();
    renderTabs();
    renderBreadcrumb();
    renderProjectTree();
    renderCanvas();
    syncActiveView();
    renderInspector();
    renderPlan();
    renderProblems();
    renderStatus();
    updatePlanCount();
    drawEdges();
    scheduleEdges();
    if (state.pendingScroll) {
      var p = state.pendingScroll;
      state.pendingScroll = null;
      var card = $('#zone-grid .module-card[data-module="' + (window.CSS && CSS.escape ? CSS.escape(p) : p.replace(/"/g, '\\"')) + '"]');
      if (card && typeof card.scrollIntoView === 'function') {
        try { card.scrollIntoView({ block: 'nearest', inline: 'nearest' }); } catch (e) {}
      }
    }
    if (state.pendingGhost) {
      var gp = state.pendingGhost;
      state.pendingGhost = null;
      var ghosts = $$('#zone-grid .module-card.is-ghost');
      for (var gi = 0; gi < ghosts.length; gi += 1) {
        if (ghosts[gi].dataset.ghost === gp) {
          try { ghosts[gi].scrollIntoView({ block: 'nearest', inline: 'nearest' }); } catch (e) {}
          break;
        }
      }
    }
  }

  // ── focus helpers ───────────────────────────────────────────────────────────
  function captureFocus(container) {
    var ae = document.activeElement;
    if (!ae || ae === document.body || !container.contains(ae)) return null;
    return ae.getAttribute('data-focus-key');
  }
  function restoreFocus(container, key) {
    if (!key) return;
    var els = container.querySelectorAll('[data-focus-key]');
    for (var i = 0; i < els.length; i += 1) {
      if (els[i].getAttribute('data-focus-key') === key) {
        try { els[i].focus({ preventScroll: true }); } catch (e) { try { els[i].focus(); } catch (e2) {} }
        return;
      }
    }
  }

  // ── loading state / boot ────────────────────────────────────────────────────
  function normalizeRaw(data) {
    if (!data || typeof data !== 'object') throw new Error('无效的 state 响应');
    var pm = data.projectMap || {};
    var as = data.assessment || {};
    var cfg = data.config || {};
    return {
      repo: data.repo || pm.repoName || 'repo',
      projectMap: Object.assign({}, pm, {
        modules: Array.isArray(pm.modules) ? pm.modules : [],
        files: Array.isArray(pm.files) ? pm.files : [],
        stats: pm.stats || {}
      }),
      assessment: Object.assign({}, as, {
        findings: Array.isArray(as.findings) ? as.findings : [],
        metrics: as.metrics || {},
        gates: Array.isArray(as.gates) ? as.gates : [],
        dimensions: Array.isArray(as.dimensions) ? as.dimensions : [],
        unknowns: Array.isArray(as.unknowns) ? as.unknowns : [],
        provenance: as.provenance || {}
      }),
      config: cfg
    };
  }
  async function fetchInitial() {
    var apiError = '';
    if (location.protocol !== 'file:') {
      try {
        var controller = typeof AbortController !== 'undefined' ? new AbortController() : null;
        var timer = controller ? setTimeout(function () { controller.abort(); }, 30000) : null;
        var res = await fetch('/api/state', { headers: { Accept: 'application/json' }, cache: 'no-store', signal: controller ? controller.signal : undefined });
        if (timer) clearTimeout(timer);
        if (!res.ok) throw new Error('HTTP ' + res.status);
        var data = await res.json();
        if (!data || !data.projectMap) throw new Error('响应缺少 projectMap');
        return { raw: normalizeRaw(data), connection: 'api', detail: '' };
      } catch (err) {
        apiError = err && err.name === 'AbortError' ? '请求超时' : (err && err.message ? err.message : String(err));
      }
    }
    var demo = window.ATLAS_DEMO;
    if (demo && demo.state) return { raw: normalizeRaw(demo.state), connection: 'demo', detail: apiError };
    throw new Error('无法连接 /api/state，且没有找到 studio/demo-state.js 的离线演示数据。' + (apiError ? '（' + apiError + '）' : ''));
  }
  function bootShow(msg, isError) {
    var b = $('#boot-screen');
    if (!b) return;
    b.style.display = 'flex';
    b.classList.remove('is-hidden');
    b.classList.toggle('is-error', !!isError);
    var m = $('#boot-msg');
    if (m) m.textContent = msg || '';
    var r = $('#boot-retry');
    if (r) r.hidden = !isError;
    var app = $('#app');
    if (app) app.dataset.ready = 'false';
  }
  function bootHide() {
    var b = $('#boot-screen');
    if (!b) return;
    b.classList.add('is-hidden');
    setTimeout(function () { if (b.classList.contains('is-hidden')) b.style.display = 'none'; }, 280);
  }
  function resetSession() {
    state.selected = null;
    state.expanded = new Set();
    state.extractSel = new Set();
    state.activeFile = null;
    state.mode = null;
    state.pendingScroll = null;
    state.pendingGhost = null;
    state.ops = [];
    state.tab = 'architecture';
    state.promptTabs = [];
    state.fileTabs = [];
    state.fileDocs = new Map();
    evidenceSeq += 1; runsSeq += 1; reviewSeq += 1;
    reviewDrafts.clear(); reviewErrors.clear(); reviewSaving = null;
    autoResetState(); // task-41 C: clear draft/apply/approval/run inputs on any full state reload
    state.evidence = null; state.evidenceError = ''; state.evidenceLoading = false; state.evidenceAt = 0;
    state.evidenceRun = '';
    state.runs = []; state.runsError = ''; state.runsLoading = false;
    state._evIndex = null; state._evIndexFor = null;
    state._mountedFile = null;
    state.focusFileOnMount = null;
    pendingClosePath = null;
    closeQuickOpen(false);
    state.rightTab = 'inspector';
    state.rightOpen = true;
    state.projectOpen = true;
    state.bottomCollapsed = false;
    state.leftActive = 'architecture';
    state.plan = null;
    state.compiling = false;
    state.compileError = null;
    state.planScrollReset = false;
    state.problemFilter = 'all';
    state.focusFinding = null;
    state.filter = '';
    state.dragFile = null;
    state._viewKey = null;
    var savedTree = loadTreeExpanded();
    state.treeExpanded = savedTree && savedTree.size ? savedTree : new Set([''].concat(D.zones.map(function (z) { return z.key; })).concat(['.autoatlas']));
    var search = $('#module-search');
    if (search) search.value = '';
    state.selected = pickDefaultModule();
  }
  var loadingState = false;
  async function loadState(manual) {
    if (loadingState) return false;
    var dirtyBeforeReload = dirtyFileCount();
    if (manual && (state.ops.length || state.fileTabs.length || dirtyBeforeReload)) {
      var okToDrop = true;
      var reloadMsg = '重新载入将丢弃 ' + state.ops.length + ' 项待确认变更并关闭已打开的编辑 / Prompt 标签' +
        (dirtyBeforeReload ? '（其中 ' + dirtyBeforeReload + ' 个文件有未保存更改）' : '') + '，继续吗？';
      try { okToDrop = window.confirm(reloadMsg); } catch (e) { okToDrop = true; }
      if (!okToDrop) return false;
    }
    loadingState = true;
    if (manual) bootShow('正在重新载入状态…', false);
    var loaded;
    try {
      loaded = await fetchInitial();
    } catch (err) {
      loadingState = false;
      bootShow('无法载入 Atlas Studio：' + (err && err.message ? err.message : err), true);
      return false;
    }
    var keepConn = state.connection;
    loadingState = false;
    state.raw = loaded.raw;
    state.connection = loaded.connection;
    state.connDetail = loaded.detail || '';
    state.repo = loaded.raw.repo || 'repo';
    D = derive(loaded.raw);
    resetSession();
    state.ready = true;
    state.loading = false;
    state.evidenceLoading = loaded.connection === 'api';
    state.runsLoading = loaded.connection === 'api';
    var app = $('#app');
    if (app) { app.dataset.ready = 'true'; app.dataset.conn = state.connection; }
    bootHide();
    renderAll();
    if (manual) {
      showToast(loaded.connection === 'api' ? '已从 /api/state 重新载入项目状态。' : '已重新载入离线演示数据' + (loaded.detail ? '（' + loaded.detail + '）' : '') + '。', 'success');
    } else if (loaded.connection === 'demo' && loaded.detail) {
      showToast('未连接到 /api/state（' + loaded.detail + '），已回退到离线演示数据。', 'warn');
    }
    // task-33: /api/state has just written the artifacts; now read the evidence projection. Failure is non-fatal.
    if (loaded.connection === 'api') {
      try { await loadEvidence({ silent: false }); } catch (e) { state.evidenceLoading = false; state.evidence = null; state.evidenceError = (e && e.message) ? e.message : String(e); }
      // task-35: runs listing is fetched after evidence (read-only; failure is non-fatal and never blocks evidence/old UI).
      try { await loadRuns({ silent: false }); } catch (e) { state.runsLoading = false; state.runs = []; state.runsError = (e && e.message) ? e.message : String(e); }
    }
    return true;
  }

  // ── event wiring ────────────────────────────────────────────────────────────
  function onFilterInput() {
    var input = $('#module-search');
    if (!input || !D) return;
    state.filter = input.value;
    // filtering always belongs to the canvas: if you type from another editor tab, jump back to it
    if (state.tab !== 'architecture') {
      state.tab = 'architecture';
      state.mode = null;
      state.leftActive = 'architecture';
    }
    renderAll();
  }
  function bindStatic() {
    $('#btn-project-toggle').addEventListener('click', toggleProject);
    $('#btn-project-close').addEventListener('click', function () {
      state.projectOpen = false;
      if (state.tab === 'architecture') state.leftActive = 'architecture';
      renderAll();
    });
    $('#btn-refresh-tree').addEventListener('click', function () { loadState(true); });
    $('#btn-expand-tree').addEventListener('click', expandAllTree);
    $('#btn-collapse-tree').addEventListener('click', collapseAllTree);
    $('#btn-undo').addEventListener('click', undoOp);
    $('#btn-clear').addEventListener('click', clearOps);
    $('#btn-compile').addEventListener('click', compile);
    $('#btn-help-top').addEventListener('click', openHelp);
    $('#btn-rail-help').addEventListener('click', openHelp);
    $('#btn-problems-toggle').addEventListener('click', toggleProblems);
    $('#bp-tab-problems').addEventListener('click', function () {
      if (state.bottomCollapsed) { state.bottomCollapsed = false; state.leftActive = 'problems'; renderAll(); }
    });
    $$('#bottom-panel .bp-filter').forEach(function (btn) {
      btn.addEventListener('click', function () {
        state.problemFilter = btn.dataset.filter;
        state.bottomCollapsed = false;
        state.leftActive = 'problems';
        renderAll();
      });
    });
    $('#gate-chip').addEventListener('click', openBlockingProblems);
    $('#sb-problems').addEventListener('click', toggleProblems);
    $('#sb-ops').addEventListener('click', openInspectorPanel);
    $('#sb-mode').addEventListener('click', function () { setTab('architecture'); });
    $('#sb-repo').addEventListener('click', function () { loadState(true); });
    $('#sb-conn').addEventListener('click', function () { loadState(true); });
    $$('[data-rail]').forEach(function (btn) {
      btn.addEventListener('click', function () { handleRail(btn.dataset.rail); });
    });
    $$('.rtab').forEach(function (btn) {
      btn.addEventListener('click', function () { setRightTab(btn.dataset.rtab); });
    });
    var search = $('#module-search');
    if (search) {
      search.addEventListener('input', onFilterInput);
      search.addEventListener('search', onFilterInput);
    }

    // editor tabs
    var tabsEl = $('#editor-tabs');
    tabsEl.addEventListener('click', function (e) {
      var close = e.target.closest('.etab-close');
      if (close) {
        e.stopPropagation();
        if (close.dataset.closeFile) requestCloseFile(close.dataset.closeFile);
        else closePromptTab(close.dataset.closeTask);
        return;
      }
      var tab = e.target.closest('.etab');
      if (tab && tab.dataset.tab) setTab(tab.dataset.tab);
    });
    tabsEl.addEventListener('keydown', function (e) {
      if (e.target.closest('.etab-close')) return; // native button handles Enter / Space
      var tab = e.target.closest('.etab');
      if (!tab) return;
      if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); setTab(tab.dataset.tab); }
    });

    // project tree
    var treeEl = $('#project-tree');
    treeEl.addEventListener('click', function (e) {
      var dir = e.target.closest('[data-tree-dir]');
      if (dir) { closePopups(); toggleTreeDir(dir.dataset.treeDir); return; }
      var data = e.target.closest('[data-tree-data]');
      if (data) { closePopups(); setTab(data.dataset.treeData); return; }
      var file = e.target.closest('[data-tree-file]');
      if (file && D) {
        var f = D.fileByPath.get(file.dataset.treeFile);
        if (f) {
          closePopups();
          openFileTab(f.path, { leftActive: 'project' });
        }
      }
    });

    // canvas: clicks, checkboxes, keyboard, dblclick
    var grid = $('#zone-grid');
    grid.addEventListener('click', function (e) {
      var exp = e.target.closest('.mc-expand');
      if (exp) { e.preventDefault(); toggleExpand(exp.dataset.module); return; }
      if (e.target.closest('.mc-files')) return;
      var card = e.target.closest('.module-card[data-module]');
      if (card) onCardActivate(card.dataset.module);
    });
    grid.addEventListener('change', function (e) {
      var cb = e.target.closest('input.file-check');
      if (cb) toggleFileCheck(cb.dataset.file, cb.checked);
    });
    grid.addEventListener('dblclick', function (e) {
      if (e.target.closest('.mc-files, .mc-expand, button, input, label, a')) return;
      var card = e.target.closest('.module-card[data-module]');
      if (card) { e.preventDefault(); toggleExpand(card.dataset.module); }
    });
    grid.addEventListener('keydown', function (e) {
      var card = e.target.closest('.module-card[data-module]');
      if (!card) return;
      if (e.target !== card) return;
      if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); onCardActivate(card.dataset.module); }
      else if (e.key === 'ArrowRight') { e.preventDefault(); if (!state.expanded.has(card.dataset.module)) toggleExpand(card.dataset.module); }
      else if (e.key === 'ArrowLeft') { e.preventDefault(); if (state.expanded.has(card.dataset.module)) toggleExpand(card.dataset.module); }
    });

    // drag & drop: file chips -> module cards
    grid.addEventListener('dragstart', function (e) {
      var row = e.target.closest('.file-row');
      if (!row || !e.dataTransfer) return;
      state.dragFile = row.dataset.file;
      try {
        e.dataTransfer.setData('text/plain', row.dataset.file);
        e.dataTransfer.setData('application/x-autoatlas-file', row.dataset.file);
        e.dataTransfer.effectAllowed = 'move';
      } catch (err) {}
      row.classList.add('is-dragging');
      $('#app').classList.add('is-file-drag');
      var srcMod = row.dataset.fromModule;
      $$('#zone-grid .module-card[data-module]').forEach(function (c) {
        c.classList.toggle('is-drop-invalid', c.dataset.module === srcMod);
      });
    });
    grid.addEventListener('dragend', function (e) {
      state.dragFile = null;
      $('#app').classList.remove('is-file-drag');
      $$('#zone-grid .file-row.is-dragging').forEach(function (r) { r.classList.remove('is-dragging'); });
      $$('#zone-grid .module-card').forEach(function (c) { c.classList.remove('is-drop-target', 'is-drop-invalid'); });
    });
    grid.addEventListener('dragover', function (e) {
      var row = e.target.closest('.file-row');
      if (row && e.dataTransfer) { e.preventDefault(); e.dataTransfer.dropEffect = 'move'; return; }
      var card = e.target.closest('.module-card[data-module]');
      if (!card) return;
      var file = state.dragFile;
      if (!file) { try { file = e.dataTransfer.getData('application/x-autoatlas-file') || e.dataTransfer.getData('text/plain'); } catch (err) { file = ''; } }
      if (!file) return;
      var f = D.fileByPath.get(file);
      if (!f || f.module === card.dataset.module) {
        if (e.dataTransfer) e.dataTransfer.dropEffect = 'none';
        return;
      }
      e.preventDefault();
      if (e.dataTransfer) e.dataTransfer.dropEffect = 'move';
      if (!card.classList.contains('is-drop-target')) {
        $$('#zone-grid .module-card.is-drop-target').forEach(function (c) { c.classList.remove('is-drop-target'); });
        card.classList.add('is-drop-target');
      }
      card._dropFile = file;
    });
    grid.addEventListener('dragleave', function (e) {
      var card = e.target.closest('.module-card[data-module]');
      if (!card) return;
      var to = e.relatedTarget;
      if (to && card.contains(to)) return;
      card.classList.remove('is-drop-target');
    });
    grid.addEventListener('drop', function (e) {
      var card = e.target.closest('.module-card[data-module]');
      if (!card) return;
      e.preventDefault();
      var file = '';
      try { file = (e.dataTransfer && (e.dataTransfer.getData('application/x-autoatlas-file') || e.dataTransfer.getData('text/plain'))) || ''; } catch (err) { file = ''; }
      if (!file) file = state.dragFile || card._dropFile || '';
      $$('#zone-grid .module-card').forEach(function (c) { c.classList.remove('is-drop-target', 'is-drop-invalid'); });
      $('#app').classList.remove('is-file-drag');
      state.dragFile = null;
      var f = D.fileByPath.get(file);
      if (!f) return;
      if (f.module === card.dataset.module) { showToast('文件已经在这个模块中，请拖到另一个模块卡片。', 'warn'); return; }
      var ok = addMoveFile(file, card.dataset.module);
      state.mode = null;
      if (ok) { state.rightTab = 'inspector'; state.rightOpen = true; }
      renderAll();
    });

    // right-click in canvas
    $('#atlas-scroll').addEventListener('contextmenu', function (e) {
      if (e.target.closest('.e-hit')) return;
      var fileRow = e.target.closest('.file-row');
      if (fileRow) {
        e.preventDefault();
        openFileMenu(e.clientX, e.clientY, fileRow.dataset.file, fileRow.dataset.fromModule);
        return;
      }
      var ghost = e.target.closest('.module-card.is-ghost');
      if (ghost) {
        e.preventDefault();
        openGhostMenu(e.clientX, e.clientY, ghost.dataset.ghost);
        return;
      }
      var card = e.target.closest('.module-card[data-module]');
      if (card) {
        e.preventDefault();
        openModuleMenu(e.clientX, e.clientY, card.dataset.module);
      }
    });

    // edges: hover/click/context menu
    var over = $('#edge-over');
    over.addEventListener('mouseover', function (e) {
      var hit = e.target.closest('.e-hit');
      if (!hit) return;
      if (hoverEdgeKey === hit.dataset.key) return;
      if (hoverEdgeKey !== null) leaveEdge();
      enterEdge(hit.dataset.key, e);
    });
    over.addEventListener('mousemove', function (e) {
      if (hoverEdgeKey !== null) positionEdgeTip(e);
    });
    over.addEventListener('mouseout', function (e) {
      var hit = e.target.closest('.e-hit');
      if (!hit) return;
      var to = e.relatedTarget;
      if (to && to.closest && to.closest('.e-hit') && to.closest('.e-hit').dataset.key === hit.dataset.key) return;
      leaveEdge();
    });
    over.addEventListener('click', function (e) {
      var hit = e.target.closest('.e-hit');
      if (!hit) return;
      var route = geomByKey.get(hit.dataset.key);
      if (!route) return;
      e.stopPropagation();
      leaveEdge();
      selectModule(route.from);
    });
    over.addEventListener('contextmenu', function (e) {
      var hit = e.target.closest('.e-hit');
      if (!hit) return;
      e.preventDefault();
      e.stopPropagation();
      var route = geomByKey.get(hit.dataset.key);
      if (!route) return;
      leaveEdge();
      openEdgeMenu(e.clientX, e.clientY, route.from, route.to);
    });
    document.addEventListener('mouseleave', function () { leaveEdge(); });

    // inspector finding rows / problems rows
    $('#inspector-body').addEventListener('click', function (e) {
      var fr = e.target.closest('[data-finding]');
      if (fr) toggleFinding(fr.dataset.finding);
    });
    $('#problems-rows').addEventListener('click', function (e) {
      var row = e.target.closest('[data-problem]');
      if (row) selectFinding(row.dataset.problem);
    });

    // popup item clicks + app menus
    ['#menu-popup', '#context-menu'].forEach(function (sel) {
      var pop = $(sel);
      pop.addEventListener('click', function (e) {
        var row = e.target.closest('.menu-row');
        if (!row || row.disabled) return;
        e.preventDefault();
        e.stopPropagation();
        var items = popupItems[sel.replace(/^#/, '')] || [];
        var item = items[Number(row.dataset.mi)];
        var trigger = popupTrigger;
        closePopups();
        if (item && typeof item.run === 'function') {
          try { item.run(); } catch (err) {
            console.error(err);
            showToast('操作失败：' + (err && err.message ? err.message : err), 'error');
          }
        }
        if (trigger && trigger.focus) { /* keep focus on the underlying control only when still present */ }
      });
      // keyboard operation: ↑↓ / Home / End move through enabled rows, Esc closes and restores focus,
      // Enter / Space use the native button click, Tab closes the popup (focus returns to the trigger).
      pop.addEventListener('keydown', function (e) {
        var rows = Array.prototype.slice.call(pop.querySelectorAll('.menu-row:not(:disabled)')).filter(function (r) { return r.offsetParent !== null; });
        var cur = rows.indexOf(document.activeElement);
        if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); var tr = popupTrigger; closePopups(); if (tr && tr.focus) tr.focus(); return; }
        if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
          if (!rows.length) return;
          e.preventDefault(); e.stopPropagation();
          var ni = cur < 0 ? (e.key === 'ArrowDown' ? 0 : rows.length - 1) : (cur + (e.key === 'ArrowDown' ? 1 : -1) + rows.length) % rows.length;
          rows[ni].focus();
          return;
        }
        if (e.key === 'Home' || e.key === 'End') {
          if (!rows.length) return;
          e.preventDefault(); e.stopPropagation();
          rows[e.key === 'Home' ? 0 : rows.length - 1].focus();
          return;
        }
        if (e.key === 'Tab') {
          e.preventDefault();
          var tr2 = popupTrigger; closePopups(); if (tr2 && tr2.focus) tr2.focus();
        }
      });
    });

    // global delegated click: data-action + menu triggers
    document.addEventListener('click', function (e) {
      var actionEl = e.target.closest('[data-action]');
      if (actionEl) {
        if (actionEl.disabled) return;
        e.preventDefault();
        handleAction(actionEl.dataset.action, actionEl, e);
        return;
      }
      var trigger = e.target.closest('.menu-trigger, #project-widget');
      if (trigger) {
        e.preventDefault();
        e.stopPropagation();
        openAppMenu(trigger);
      }
    });

    // menubar: ArrowLeft / ArrowRight move between visible triggers (and switch an open menu),
    // ArrowDown opens the focused trigger (focus then lands on its first enabled item).
    var menubarEl = $('#menubar');
    if (menubarEl) {
      menubarEl.addEventListener('keydown', function (e) {
        var trg = e.target.closest('.menu-trigger');
        if (!trg) return;
        var list = $$('#menubar .menu-trigger').filter(function (b) { return b.offsetParent !== null; });
        var i = list.indexOf(trg);
        if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
          e.preventDefault();
          var next = list[(i + (e.key === 'ArrowRight' ? 1 : list.length - 1)) % list.length];
          if (!next) return;
          next.focus();
          if (!$('#menu-popup').hidden) openAppMenu(next);
        } else if (e.key === 'ArrowDown' && $('#menu-popup').hidden) {
          e.preventDefault();
          openAppMenu(trg);
        }
      });
    }

    // keyboard activation for role=button elements with data-action (task cards)
    document.addEventListener('keydown', function (e) {
      if (e.key !== 'Enter' && e.key !== ' ') return;
      var el = e.target.closest && e.target.closest('[data-action][role="button"]');
      if (!el) return;
      if (e.target.closest('button')) return;
      e.preventDefault();
      el.click();
    });

    // close popups on outside pointer / scroll / resize
    document.addEventListener('pointerdown', function (e) {
      if ($('#menu-popup').hidden && $('#context-menu').hidden) return;
      if (e.target.closest('.menu-popup')) return;
      if (e.target.closest('.menu-trigger, #project-widget')) return;
      closePopups();
    }, true);
    window.addEventListener('resize', function () {
      closePopups(); hideEdgeTip(); leaveEdge();
      applyPanelWidths();
      clampOpenFloatings();
      scheduleEdges();
    });
    window.addEventListener('scroll', function (e) {
      var t = e.target;
      if (t && t.closest && t.closest('.menu-popup')) return;
      if (!$('#menu-popup').hidden || !$('#context-menu').hidden) closePopups();
      if (hoverEdgeKey !== null) leaveEdge();
    }, true);

    // bottom-panel resize handle
    var resizer = $('#bp-resizer');
    var resizeState = null;
    if (resizer) {
      resizer.addEventListener('pointerdown', function (e) {
        if (e.button !== undefined && e.button !== 0) return;
        if (state.bottomCollapsed) return;
        e.preventDefault();
        resizeState = { startY: e.clientY, startH: $('#bottom-panel').getBoundingClientRect().height };
        try { resizer.setPointerCapture(e.pointerId); } catch (err) {}
        resizer.classList.add('is-dragging');
        document.body.style.cursor = 'ns-resize';
      });
      resizer.addEventListener('pointermove', function (e) {
        if (!resizeState) return;
        var dy = resizeState.startY - e.clientY;
        var maxH = Math.max(170, Math.floor(window.innerHeight * 0.56));
        state.bottomHeight = clamp(Math.round(resizeState.startH + dy), 96, maxH);
        $('#app').style.setProperty('--bottom-h', state.bottomHeight + 'px');
      });
      var endResize = function (e) {
        if (!resizeState) return;
        resizeState = null;
        resizer.classList.remove('is-dragging');
        document.body.style.cursor = '';
        try { resizer.releasePointerCapture(e.pointerId); } catch (err) {}
      };
      resizer.addEventListener('pointerup', endResize);
      resizer.addEventListener('pointercancel', endResize);
    }

    // keyboard shortcuts
    document.addEventListener('keydown', function (e) {
      var openDialog = document.querySelector('dialog[open]');
      if (openDialog) return; // native dialog handles Esc
      var ae = document.activeElement;
      var textLike = !!ae && (ae.tagName === 'TEXTAREA' || ae.isContentEditable || (ae.tagName === 'INPUT' && !/^(checkbox|radio|button|submit|reset)$/.test(ae.type || 'text')));
      var keyLower = String(e.key || '').toLowerCase();
      // quick open (works from any editor tab / textarea)
      if ((e.ctrlKey || e.metaKey) && keyLower === 'p' && !e.altKey) {
        e.preventDefault();
        if (quickOpenOpen) closeQuickOpen(); else openQuickOpen();
        return;
      }
      if (quickOpenOpen) {
        if (e.key === 'Escape') { e.preventDefault(); closeQuickOpen(); return; }
        if (e.key === 'ArrowDown') { e.preventDefault(); moveQuickSel(1); return; }
        if (e.key === 'ArrowUp') { e.preventDefault(); moveQuickSel(-1); return; }
        if (e.key === 'Enter') { e.preventDefault(); chooseQuickIndex(quickOpenSel); return; }
        if (e.key === 'Tab') { e.preventDefault(); return; }
        return;
      }
      // task-27: in-file find / replace (Ctrl+F / Ctrl+H) — only for the ready file editor;
      // never hijacks dialogs (handled at the top), quick open (returns above) or other text inputs.
      if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && (keyLower === 'f' || keyLower === 'h')) {
        var fdocKey = state.tab.indexOf('file:') === 0 ? state.fileDocs.get(state.tab.slice(5)) : null;
        var aeIsFindInput = !!(ae && (ae.id === 'find-input' || ae.id === 'find-replace'));
        var aeIsOtherEditable = !!(ae && (ae.tagName === 'TEXTAREA' || ae.isContentEditable || ae.tagName === 'INPUT') && !aeIsFindInput && ae.id !== 'file-textarea' && !(ae.closest && ae.closest('#file-find')));
        var findEligible = !!(fdocKey && fdocKey.status === 'ready' && state.connection === 'api' && $('#file-textarea') && !aeIsOtherEditable);
        if (findEligible) {
          e.preventDefault();
          e.stopPropagation();
          openFindBar(keyLower === 'h' ? 'replace' : 'find');
          return;
        }
        // not eligible: Ctrl+F falls through to the existing module-search / native behaviour; Ctrl+H is left alone.
      }
      // save current file (Ctrl+S); never let the browser "Save page" dialog pop up in the app
      if ((e.ctrlKey || e.metaKey) && keyLower === 's' && !e.altKey) {
        e.preventDefault();
        if (state.tab.indexOf('file:') === 0) saveFileDoc(state.tab.slice(5));
        return;
      }
      // Alt+1 / Alt+2 / Alt+3: toggle Project / Problems / right panel (same as View menu)
      if (e.altKey && !e.ctrlKey && !e.metaKey) {
        var altDigit = (e.code && /^Digit[123]$/.test(e.code)) ? e.code.slice(5) : ((e.key === '1' || e.key === '2' || e.key === '3') ? e.key : '');
        if (altDigit) {
          e.preventDefault();
          if (altDigit === '1') toggleProject();
          else if (altDigit === '2') toggleProblems();
          else toggleRightPanel();
          return;
        }
      }
      if (e.key === 'Escape') {
        if (!$('#menu-popup').hidden || !$('#context-menu').hidden) { var tr = popupTrigger; closePopups(); if (tr) tr.focus(); e.preventDefault(); return; }
        if (findState.open) { e.preventDefault(); closeFindBar({ focusEditor: true }); return; }
        if (state.mode) { state.mode = null; renderAll(); e.preventDefault(); return; }
        var searchEl = $('#module-search');
        if (state.filter && (ae === searchEl || e.target === searchEl)) {
          clearFilter();
          try { if (searchEl) searchEl.blur(); } catch (err) {}
          e.preventDefault();
          return;
        }
        if (state.focusFinding) { state.focusFinding = null; renderAll(); e.preventDefault(); return; }
        return;
      }
      if ((e.ctrlKey || e.metaKey) && keyLower === 'z' && !e.shiftKey) {
        if (textLike) return;
        e.preventDefault();
        undoOp();
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
        e.preventDefault();
        compile();
        return;
      }
      if ((e.ctrlKey || e.metaKey) && keyLower === 'f') {
        if (ae && ae.tagName === 'TEXTAREA') return; // keep the browser's native find inside the code editor
        e.preventDefault();
        var s = $('#module-search');
        if (s) { s.focus(); s.select(); }
        return;
      }
      if (e.key === 'F2' && !textLike) {
        e.preventDefault();
        if (state.selected && state.tab === 'architecture') openRenameDialog();
        return;
      }
      if (e.key === '/' && !textLike && !e.ctrlKey && !e.metaKey && !e.altKey) {
        e.preventDefault();
        var s2 = $('#module-search');
        if (s2) { s2.focus(); s2.select(); }
        return;
      }
    });

    // resize observer: keep SVG edges glued to the DOM layout
    if (typeof ResizeObserver !== 'undefined') {
      var rafPending = false;
      var ro = new ResizeObserver(function () {
        if (rafPending) return;
        rafPending = true;
        requestAnimationFrame(function () { rafPending = false; if (state.ready && D) drawEdges(); });
      });
      ro.observe($('#atlas-stage'));
    }

    // boot retry
    $('#boot-retry').addEventListener('click', function () { loadState(false); });
  }

  // ── boot ────────────────────────────────────────────────────────────────────
  function init() {
    initDesktopWindow();
    loadPanelWidths();
    applyPanelWidths();
    bindStatic();
    bindNewUi();
    initDialogs();
    window.addEventListener('load', initDesktopWindow);
    loadState(false).catch(function (err) {
      console.error(err);
      bootShow('Atlas Studio 启动失败：' + (err && err.message ? err.message : err), true);
    });
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
  else init();
})();
