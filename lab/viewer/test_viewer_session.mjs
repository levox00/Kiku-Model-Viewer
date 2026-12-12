import assert from 'node:assert/strict';
import {test} from 'node:test';
import {connectViewer, viewerActions} from './viewer_session.mjs';

async function fixture() {
  const state = {app:'Test title', modelId:'digest', path:'D:\\models\\Ä.model3.json', name:'Ä',
    values:{Angle:1, Eye:0.6}, playback:{expressions:{}}};
  const actions = {
    hotkeyDetails:[{name:'Play', hotkeyID:'a', type:'TriggerAnimation', file:'a.motion3.json'},
      {name:'Grin', hotkeyID:'b', type:'ToggleExpression', file:'smile.exp3.json'}],
    expressionDetails:[{name:'Smile', file:'smile.exp3.json', parameters:[{name:'Eye', value:1}]}],
  };
  const calls = [];
  let disconnects = 0;
  const client = await viewerActions(async (op, args) => {
    calls.push({op, args});
    if (calls.length > 1) assert.equal(args.modelId, 'digest');
    if (op === 'status') return {...state};
    if (op === 'inspect') {
      if (args.section === 'actions') return {actions};
      if (args.section === 'drawables') return {drawables:[{id:'Mesh'}], drawablesTotal:1};
      const id = ['Angle', 'Eye'][args.offset];
      return {parameters:[{id, min:-30, max:30, default:0, value:-12}], parametersTotal:2};
    }
    if (op === 'expression') state.playback.expressions = args.active ? {[args.name]:1} : {};
    return {modelId:state.modelId};
  }, () => { disconnects++; });
  return {client, state, actions, calls, disconnects:() => disconnects};
}

test('viewer identity and coherent parameter values across metadata pages', async () => {
  const {client, state, calls} = await fixture();
  const current = await client.request('CurrentModel');
  assert.equal(current.modelID, state.modelId);
  assert.equal(current.source, 'Test title');
  assert.equal(current.developmentOnly, true);
  assert.equal(current.live2DModelName, 'Ä.model3.json');
  assert.equal(current.numberOfLive2DArtmeshes, 1);
  assert.deepEqual((await client.request('ArtMeshList')).artMeshNames, ['Mesh']);
  const first = await client.request('Live2DParameterList');
  assert.deepEqual(first.parameters.map(p => [p.name, p.value]), [['Angle', 1], ['Eye', 0.6]]);
  state.values.Angle = 7;
  assert.equal((await client.request('Live2DParameterList')).parameters[0].value, 7);
  assert.equal(calls.filter(c => c.args.section === 'parameters').length, 2);
  state.modelId = 'changed';
  await assert.rejects(client.request('Live2DParameterList'), /model changed/);
});

test('hotkey ID drives the bound action, expression readback reflects active weights', async () => {
  const {client, calls, actions} = await fixture();
  const list = await client.request('HotkeysInCurrentModel');
  assert.deepEqual(list.availableHotkeys, actions.hotkeyDetails);
  const ack = await client.request('HotkeyTrigger', {hotkeyID:'a'});
  assert.equal(ack.hotkeyID, 'a');
  assert.deepEqual(calls.at(-1), {op:'hotkey', args:{name:'Play', modelId:'digest'}});
  await client.request('ExpressionActivation', {expressionFile:'smile.exp3.json', active:true, fadeTime:0});
  const [exp] = (await client.request('ExpressionState', {details:true})).expressions;
  assert.equal(exp.active, true);
  assert.equal(exp.parameters[0].value, 1);
  assert.deepEqual(exp.usedInHotkeys, [{name:'Grin', id:'b'}]);
  await client.request('ExpressionActivation', {expressionFile:'smile.exp3.json', active:false});
  assert.equal((await client.request('ExpressionState')).expressions[0].active, false);
  actions.hotkeyDetails[1].hotkeyID = 'a';
  await assert.rejects(client.request('HotkeyTrigger', {hotkeyID:'a'}), /ambiguous/);
  await assert.rejects(client.request('HotkeyTrigger', {hotkeyID:'missing'}), /Unknown/);
  assert.equal(calls.filter(c => c.op === 'hotkey').length, 1);
});

test('tracking is one manual patch, invalid and unsupported modes never write', async () => {
  const {client, calls} = await fixture();
  const angle = {id:'FaceAngleX', value:-10};
  const result = await client.request('InjectParameterData', {mode:'set', parameterValues:[angle]});
  assert.equal(result.expires, false);
  assert.deepEqual(JSON.parse(JSON.stringify(calls.at(-1))),
    {op:'track', args:{modelId:'digest', values:{FaceAngleX:-10}}});
  for (const payload of [{mode:'add', parameterValues:[angle]}, {parameterValues:[angle, angle]},
    {parameterValues:[{...angle, weight:0.5}]}, {parameterValues:[{...angle, value:NaN}]}]) {
    await assert.rejects(client.request('InjectParameterData', payload));
  }
  assert.equal(calls.length, 2);
});

test('no VTS authentication, unrelated model or requests after disconnect', async () => {
  const {client, calls, disconnects} = await fixture();
  for (const type of ['AuthenticationToken', 'Authentication', 'ModelLoad', 'APIState', 'ArtMeshAtPosition'])
    await assert.rejects(client.request(type), {code:'VIEWER_UNSUPPORTED'});
  await assert.rejects(client.request('HotkeyTrigger', {hotkeyID:'a', modelID:'different'}), /Wrong viewer/);
  client.close();
  client.close();
  assert.equal(disconnects(), 1);
  await assert.rejects(client.request('CurrentModel'), /closed/);
  assert.equal(calls.length, 1);
  await assert.rejects(connectViewer('../other'), /Invalid viewer session/);
});
