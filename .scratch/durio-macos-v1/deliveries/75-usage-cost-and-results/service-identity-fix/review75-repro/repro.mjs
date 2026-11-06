import assert from 'node:assert/strict';
import { attemptCost, attemptCostLines } from '../review75-pinned/apps/desktop/src/costView.ts';
const T0 = Date.UTC(2026, 10, 1);
// Fixtures preserve candidate ProviderBinding field names and the distinct SavedModelSettings identities.
// No product runtime, credentials, GUI, network or persisted app-data is used.
const settingsA = { revision: 1, serviceId: 1, settings: {label: 'OpenDesign', baseUrl: 'https://service-a.invalid', modelId: 'm1', credentialName: 'account-a'} };
const settingsB = { revision: 2, serviceId: 2, settings: {label: 'OpenDesign', baseUrl: 'https://service-b.invalid', modelId: 'm1', credentialName: 'account-b'} };
// Corresponds to run_manager.rs:848-865: model_service is model.view.label, model_source identifies settings revision.
const binding = s => ({ agentProvider: 'pi', sdkPackage: 'fixture', sdkVersion: 'fixture', adapterVersion: 'fixture', modelService: s.settings.label, modelId: s.settings.modelId, protocol: 'openai-responses', upstreamBaseUrl: s.settings.baseUrl, relayEndpoint: 'http://127.0.0.1:1', credentialSource: `fixture settings revision ${s.revision}`, modelSource: {kind: 'settings', revision: s.revision}, parameters: null });
const a = {id:'a1', attemptNo:1, method:'POST', path:'/responses', state:'completed', recordedAt:T0+10, sentAt:T0+10, httpStatus:200, endedAt:T0+20, usage:{finalReport:{raw:'{}',source:'response.completed',inputTokens:1000,cachedInputTokens:200,outputTokens:100,reasoningTokens:0,totalTokens:1100},snapshot:null,late:null},error:null,hasResponseRecord:true};
const rule = {modelService: 'OpenDesign',modelId:'m1',protocol:'openai-responses',version:1,currency:'USD',inputPerMtok:'2',cachedInputPerMtok:'0.5',outputPerMtok:'8',effectiveAt:T0,savedAt:T0,note:'Price for service A'};
const book={rules:[rule],rates:[]};
const costA=attemptCost(a,binding(settingsA),book);
const costB=attemptCost({...a,id:'a2'},binding(settingsB),book);
assert.notEqual(settingsA.serviceId,settingsB.serviceId);
assert.notEqual(binding(settingsA).upstreamBaseUrl,binding(settingsB).upstreamBaseUrl);
assert.equal(costA.kind,'priced');
assert.deepEqual(costB,costA,'Different persisted service identities and endpoints are ignored by the candidate price matcher');
const renamed={...settingsA,revision:3,settings:{...settingsA.settings,label:'Renamed'}};
const renamedCost=attemptCost({...a,id:'a3'},binding(renamed),book);
assert.equal(renamed.serviceId,settingsA.serviceId);
assert.equal(renamedCost.kind,'unknown','Renaming the same persisted service loses its existing scope');
console.log(JSON.stringify({candidate:'5f48b50fc7c59b00c722a27407930c65f76bc388',source:'apps/desktop/src/costView.ts',runtime:process.version,distinctServices:{settingsA,settingsB,costA:attemptCostLines(costA),costB:attemptCostLines(costB)},sameServiceRenamed:{serviceId:renamed.serviceId,cost:attemptCostLines(renamedCost)},limitations:'Synthetic pure-function reproduction; actual Rust save/delete/model execution was read, not run; no GUI/default appdata/network/credentials/fullhook.'},null,2));
