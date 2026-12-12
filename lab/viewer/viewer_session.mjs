// Development action adapter. viewer model digests deliberately stay distinct from VTS IDs.
// Only the existing Python MCP process handles the local session and its protected token.
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';



export async function connectViewer(session = 'default') {
  if (!/^[a-zA-Z0-9][a-zA-Z0-9_-]{0,47}$/.test(session)) throw Error('Invalid viewer session');
  const script = fileURLToPath(new URL('./viewer_mcp.py', import.meta.url));
  const proc = spawn('python', [script, '--session', session], {
    stdio: ['pipe', 'pipe', 'inherit'], windowsHide: true,
  });
  let closed = false, sequence = 0;
  const pending = new Map();
  function close(reason = Error('viewer viewer connection closed')) {
    if (closed) return;
    closed = true;
    for (const waiter of pending.values()) waiter.reject(reason);
    pending.clear();
    proc.stdin.end();
  }
  proc.once('error', close);
  proc.stdin.on('error', close);
  proc.once('close', () => close());
  createInterface({input: proc.stdout}).on('line', line => {
    let response;
    try { response = JSON.parse(line); } catch { return close(Error('Invalid viewer MCP frame')); }
    const waiter = pending.get(response.id);
    if (!waiter) return;
    if (response.error) waiter.reject(Error(response.error.message));
    else waiter.resolve(response.result);
  });
  async function rpc(method, params, timeout = 7000) {
    if (closed) throw Error('viewer viewer connection closed');
    const id = ++sequence;
    const waiter = Promise.withResolvers();
    pending.set(id, waiter);
    const timer = setTimeout(() => waiter.reject(Error('viewer viewer request timed out')), timeout);
    try {
      proc.stdin.write(JSON.stringify({jsonrpc:'2.0', id, method, params}) + '\n');
      return await waiter.promise;
    } finally {
      pending.delete(id);
      clearTimeout(timer);
    }
  }
  try {
    const info = await rpc('initialize', {protocolVersion:'2025-11-25', capabilities:{},
      clientInfo:{name:'viewer action adapter', version:'1.0'}});
    if (info.serverInfo.name !== 'model-viewer') throw Error('Wrong MCP server');
    proc.stdin.write('{"jsonrpc":"2.0","method":"notifications/initialized"}\n');
    return await viewerActions(async (op, args, timeout) => {
      const reply = await rpc('tools/call', {name:'viewer_' + op, arguments:args}, timeout);
      if (reply.isError) throw Error(reply.content[0].text);
      return JSON.parse(reply.content[0].text);
    }, close);
  } catch (error) {
    close();
    throw error;
  }
}

function unique(items, predicate, label) {
  const matches = items.filter(predicate);
  if (matches.length !== 1) throw Error('Unknown or ambiguous viewer ' + label);
  return matches[0];
}

// Keep metadata separate from frame values. Even large models get one atomic status read per sample.
export async function viewerActions(call, disconnect = () => {}) {
  const initial = await call('status', {});
  const source = {source:initial.app, developmentOnly:true};
  const modelID = initial.modelId;
  if (!modelID) throw Error('No active viewer model');
  const model = {...source, modelID, modelName:initial.name, modelLoaded:true};
  let parameters, meshCount, closed = false;
  async function request(type, data = {}, timeout = 7000) {
    if (closed) throw Error('viewer viewer connection closed');
    if (!data || typeof data !== 'object' || Array.isArray(data)) throw Error('Expected request data object');
    if (data.modelID !== undefined && data.modelID !== modelID) throw Error('Wrong viewer model ID');
    if (data.itemInstanceID || data.live2DItemFileName) throw Error('viewer actions target only the main model');
    const run = async (op, args = {}) => {
      const reply = await call(op, {...args, modelId:modelID}, timeout);
      if (reply.modelId !== undefined && reply.modelId !== modelID) throw Error('viewer model changed');
      return reply;
    };
    const actions = async () => (await run('inspect', {section:'actions'})).actions;
    async function list(section) {
      const rows = [];
      while (true) {
        const page = await run('inspect', {section, offset:rows.length, limit:250});
        rows.push(...page[section]);
        const total = page[section + 'Total'];
        if (rows.length === total) return rows;
        if (!Number.isSafeInteger(total) || rows.length > total || !page[section].length)
          throw Error('Incomplete viewer inspection');
      }
    }
    switch (type) {
      case 'CurrentModel': {
        const current = await run('status');
        meshCount ??= (await run('inspect', {section:'drawables', limit:1})).drawablesTotal;
        return {...model, live2DModelName:current.path.split(/[\\/]/).at(-1), viewerView:current.view,
          numberOfLive2DArtmeshes:meshCount};
      }
      case 'Live2DParameterList': {
        parameters ??= await list('parameters');
        const {values} = await run('status');
        return {...model, parameters:parameters.map(p => {
          if (!Number.isFinite(values[p.id])) throw Error('Missing Live2D readback for ' + p.id);
          return {name:p.id, value:values[p.id], min:p.min, max:p.max, defaultValue:p.default};
        })};
      }
      case 'ArtMeshList': {
        const artMeshNames = (await list('drawables')).map(d => d.id);
        return {...model, artMeshNames, numberOfArtMeshNames:artMeshNames.length};
      }
      case 'HotkeysInCurrentModel':
        return {...model, availableHotkeys:(await actions()).hotkeyDetails};
      case 'HotkeyTrigger': {
        const hotkey = unique((await actions()).hotkeyDetails,
          h => h.hotkeyID === data.hotkeyID || h.name === data.hotkeyID, 'hotkey');
        await run('hotkey', {name:hotkey.name});
        return {...source, hotkeyID:hotkey.hotkeyID};
      }
      case 'InjectParameterData': {
        if ((data.mode ?? 'set') !== 'set' || !Array.isArray(data.parameterValues) || !data.parameterValues.length)
          throw Error('viewer tracking requires mode=set and parameterValues');
        const values = Object.create(null);
        for (const row of data.parameterValues) {
          if (typeof row?.id !== 'string' || !row.id || !Number.isFinite(row.value) ||
              Object.hasOwn(values, row.id) || (row.weight ?? 1) !== 1)
            throw Error('Expected distinct tracking IDs, finite values and weight=1');
          values[row.id] = row.value;
        }
        await run('track', {values});
        return {...source, tracking:'manual', expires:false};
      }
      case 'ExpressionState': {
        const defs = await actions();
        const {playback} = await run('status');
        const expressions = defs.expressionDetails.filter(e => !data.expressionFile || data.expressionFile === e.file)
          .map(({name, file, parameters}) => {
            const state = {name, file, active:Object.hasOwn(playback.expressions, name)};
            if (data.details) {
              if (!parameters) throw Error('Expression parameter details unavailable');
              state.parameters = parameters;
              state.usedInHotkeys = defs.hotkeyDetails.filter(h => h.file === file)
                .map(h => ({name:h.name, id:h.hotkeyID}));
            }
            return state;
          });
        return {...model, expressions};
      }
      case 'ExpressionActivation': {
        if (typeof data.active !== 'boolean' || (data.fadeTime ?? 0) !== 0)
          throw Error('viewer expressions require active and support only fadeTime=0');
        const expression = unique((await actions()).expressionDetails, e => e.file === data.expressionFile, 'expression');
        await run('expression', {name:expression.name, active:data.active});
        return {...source};
      }
      default:
        throw Object.assign(Error('Model Viewer does not support ' + type), {code:'VIEWER_UNSUPPORTED'});
    }
  }
  return {...source, request, close() { if (!closed) disconnect(); closed = true; }};
}
