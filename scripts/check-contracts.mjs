import {execFileSync} from 'node:child_process';
import {readFileSync,unlinkSync} from 'node:fs';
import assert from 'node:assert/strict';
import Ajv from 'ajv/dist/2020.js';
import addFormats from 'ajv-formats';
const schema=JSON.parse(readFileSync('contracts/openapi.json','utf8'));
const ajv=new Ajv({strict:false});addFormats(ajv);
for(const name of Object.keys(schema.components.schemas))ajv.compile({components:schema.components,$ref:`#/components/schemas/${name}`});
const resource=ajv.compile({components:schema.components,$ref:'#/components/schemas/Resources'});
assert.equal(resource({metal:'9007199254740993',crystal:'0',deuterium:'0'}),true);
for(const metal of ['01','1e6','-1','9223372036854775808'])assert.equal(resource({metal,crystal:'0',deuterium:'0'}),false,`invalid decimal ${metal}`);
const stack=ajv.compile({components:schema.components,$ref:'#/components/schemas/ShipRequest'});
assert.equal(stack({owner:'00000000-0000-4000-8000-000000000001',ship_type:'SmallCargo',count:'0'}),false);
const output='target/contract-check.ts';
try{execFileSync('npx',['openapi-typescript','contracts/openapi.json','-o',output],{stdio:'pipe'});assert.equal(readFileSync(output,'utf8'),readFileSync('apps/web/src/contracts.ts','utf8'),'Generated contract drift: run npm run contracts');}finally{try{unlinkSync(output)}catch{}}
console.log('OpenAPI schemas compile and generated TypeScript has no drift.');

const id='00000000-0000-4000-8000-000000000001';
const definitions = schema.components.schemas;
const authorResponse = ajv.compile({components: schema.components, $ref: '#/components/schemas/PressAuthor'});
const author = {id, byline:'M. Vell', desk:'editor', kind:'staff', bio:'Edits the Record.', hired_at:1,
 dismissed_at:null, dismissal_reason:null, predecessor:null, successor:null, personnel_clipping:null, article_count:0};
assert.ok(authorResponse(author));
assert.equal(authorResponse({...author, persona:'private instructions'}),false);
assert.equal(definitions.Clipping.required.includes('author_id'),false,'historical printed clippings decode without a credit');
const pressMail = ajv.compile({components:schema.components,$ref:'#/components/schemas/SocialQuery'});
assert.ok(pressMail({type:'PressNotices',cursor:null,limit:24,archived:false,unread_only:true}));
assert.ok(pressMail({type:'UnreadSummary',include_press:true}));
assert.equal(pressMail({type:'PressNotices',cursor:null,limit:24,player:id}),false);
const correctionsPath = '/v1/public/universes/{universe}/newspaper/clippings/{clipping}/corrections';
const correctionsResponse = schema.paths[correctionsPath].get.responses['200'].content['application/json'].schema;
const corrections = ajv.compile({ components: schema.components, ...correctionsResponse });
assert.ok(corrections([]));
assert.ok(corrections([{ id, headline: 'The cargo was crystal' }]));
assert.equal(corrections([{ id, headline: 'The cargo was crystal', sources: [id] }]), false);
assert.equal(corrections({ corrections: [] }), false);
const context={binding:{account:id,player:id,universe:id,epoch:id},request_id:id};
for(const endpoint of ['quotes','progression-options']) {
 const definition=schema.paths[`/v1/universes/{universe}/${endpoint}`].post.requestBody.content['application/json'].schema;
 const request=ajv.compile({components:schema.components,...definition});
 assert.ok(request({context,request:{type:'Manufacture',body:id,item:{kind:'Ship',id:'Recycler'},quantity:'2'}}),`${endpoint} must expose progression requests`);
 assert.equal(request({context,request:{type:'Manufacture',body:id,item:{kind:'Ship',id:'Recycler'},quantity:2}}),false);
}
const rejection=ajv.compile({components:schema.components,$ref:'#/components/schemas/Problem4'});
assert.ok(rejection({type:'about:blank',status:422,code:'GameRejected',game_code:'LabLocked'}));
console.log('Progression request bodies and typed rejection schemas verified.');

// Only external submission identities are version-constrained. Existing receipts and
// query/request IDs still represent historical UUIDs.
const submissionId = ajv.compile(schema.components.schemas.CommandSubmissionId);
assert.ok(submissionId('0000000f-4240-7123-8123-123456789abc'));
assert.ok(submissionId(id), 'finite UUIDv4 writer bridge');
assert.equal(submissionId('0000000f-4240-5123-8123-123456789abc'), false);
for (const name of ['Problem', 'Problem4']) {
  const problem = ajv.compile({components:schema.components,$ref:`#/components/schemas/${name}`});
  for (const [status, code] of [[409, 'COMMAND_EXPIRED'], [410, 'COMMAND_HISTORY_EXPIRED'], [400, 'COMMAND_IN_FUTURE'], [426, 'COMMAND_ID_UNSUPPORTED']]) {
    assert.ok(problem({type:'about:blank', status, code}));
  }
}

const ownMission=ajv.compile({components:schema.components,$ref:'#/components/schemas/OwnMission4'});
const activeFleet={id,intent:{origin:id,destination:{type:'Body',id,expected_kind:'Planet',expected_owner:id},mission:'Transport',ships:[{owner:id,ship_type:'SmallCargo',count:'1'}],cargo:{metal:'0',crystal:'0',deuterium:'0'},speed_percent:100},origin:{galaxy:1,system:1,position:1},destination:{galaxy:1,system:1,position:2},leg:'Outbound',ships:[{ship_type:'SmallCargo',count:'1'}],cargo:{metal:'0',crystal:'0',deuterium:'0'},due_at:2000,launched_at:1000,duration_ms:1000,paid_fuel:'1000000',can_recall:true};
assert.ok(ownMission(activeFleet));assert.ok(ownMission({...activeFleet,leg:'Returning',can_recall:false}));
for(const leg of ['Returned','Destroyed'])assert.equal(ownMission({...activeFleet,leg}),false,'Own mission projection must contain only occupied fleet slots');
console.log('Protocol-4 active-fleet projection excludes terminal legs.');

const bootstrap=ajv.compile({components:schema.components,$ref:'#/components/schemas/Bootstrap'});
const guest={version:1,signup_enabled:true,result:{status:'anonymous'}};
assert.ok(bootstrap(guest));
assert.ok(bootstrap({...guest,result:{status:'unavailable',code:'Unavailable'}}));
const bootstrapSession={account:id,csrf:'csrf',expires_at:1000,memberships:[]};
for(const game of [{status:'no_membership'},{status:'unavailable',code:'Unavailable'}])
 assert.ok(bootstrap({...guest,result:{status:'authenticated',session:bootstrapSession,game}}));
for(const invalid of [{...guest,version:2},{...guest,result:{status:'unknown'}},{...guest,token:'private'},{...guest,result:{status:'authenticated',session:bootstrapSession,game:{status:'ready'}}}])assert.equal(bootstrap(invalid),false);
console.log('Bootstrap variants reject unknown versions, private fields, and incomplete snapshots.');

const battleRound = ajv.compile({ components: schema.components, $ref: '#/components/schemas/BattleRound4' });
const roundCounts = { number: 1, start: [], end: [] };
const legacyFire = { shots: '2', raw_attack_ticks: '13000000', shield_removed_ticks: '3000000', hull_removed_ticks: '10000000', explosions: '0' };
const attributedFire = { owner: id, origin: { Fleet: id }, side: 'Attacker', ...legacyFire };
assert.ok(battleRound({ ...roundCounts, ...legacyFire }), 'historical combined reports remain readable');
assert.ok(battleRound({ ...roundCounts, fire: [attributedFire] }), 'new reports record fire by shooter');
assert.equal(battleRound({ ...roundCounts, ...legacyFire, fire: [attributedFire] }), false, 'do not store duplicate aggregate fire');
assert.equal(battleRound(roundCounts), false, 'rounds require recorded fire');
assert.equal(battleRound({ ...roundCounts, fire: [{ ...attributedFire, shots: '-1' }] }), false);
assert.equal(battleRound({ ...roundCounts, fire: [{ ...attributedFire, side: 'Unknown' }] }), false);
console.log('Combat rounds accept historical totals or attributed fire, never both.');

const espionage = ajv.compile({ components: schema.components, $ref: '#/components/schemas/EspionagePayload4' });
const reportPreview = ajv.compile({ components: schema.components, $ref: '#/components/schemas/ReportPreview4' });
const observed = JSON.parse(readFileSync('contracts/fixtures/espionage-expanded.json', 'utf8'));
for (const name of ['Nova Roma', null, undefined]) {
 const target = { ...observed.target, name };
 if (name === undefined) delete target.name;
 assert.ok(espionage({ ...observed, target }), 'named, unnamed and historical report targets remain valid');
 assert.ok(reportPreview({ kind: 'Espionage', target }), 'report previews accept the recorded planet name');
}
console.log('Espionage target names are compatible with historical reports and previews.');

const combatPayload = ajv.compile({ components: schema.components, $ref: '#/components/schemas/CombatPayload4' });
const battle = { kind: 'Combat', at: 1000, target: { galaxy: 1, system: 2, position: 3 }, outcome: 'Draw', participants: [], rounds: [], survivors: [], gross_losses: [], recovered: [], debris: { metal: '0', crystal: '0', deuterium: '0' }, loot: { metal: '0', crystal: '0', deuterium: '0' } };
for (const identity of [{}, { target_name: null }, { target_name: 'Nova Roma', target_kind: 'Planet' }, { target_name: 'Luna', target_kind: 'Moon' }]) {
 assert.ok(combatPayload({ ...battle, ...identity }), 'combat snapshots retain legacy compatibility');
 assert.ok(reportPreview({ kind: 'Combat', target: battle.target, ...identity }));
}
assert.equal(combatPayload({ ...battle, target_name: 42 }), false);
assert.equal(combatPayload({ ...battle, target_kind: 'Unknown' }), false);
assert.equal(reportPreview({ kind: 'ContactLost', target: battle.target, target_name: 'Hidden' }), false);
assert.ok(espionage({ ...observed, target: { ...observed.target, kind: 'Moon', name: 'Luna' } }));
assert.ok(reportPreview({ kind: 'ContactLost', target: battle.target, target_kind: 'Moon' }));
console.log('Historical reports retain endpoint kinds; restricted previews exclude defender names.');
const participant = { owner: id, origin: { Fleet: id }, side: 'Attacker', units: [], technology: [0, 0, 0] };
const location = { coordinates: battle.target, name: 'Launch colony', kind: 'Moon' };
for (const evidence of [{}, { location }, { location: { coordinates: battle.target, name: null, kind: null } }]) {
 assert.ok(combatPayload({ ...battle, participants: [{ ...participant, ...evidence }] }), 'participant location is optional, historical evidence');
}
for (const invalid of [{ ...location, name: 42 }, { ...location, kind: 'Unknown' }, { ...location, coordinates: {} }, { ...location, coordinates_hidden: true }, { ...location, private: 'secret' }]) {
 assert.equal(combatPayload({ ...battle, participants: [{ ...participant, location: invalid }] }), false, 'private reports require a valid allowlisted location');
}
console.log('Combat participant locations accept legacy and unnamed observations and reject malformed evidence.');


for (const [path, operations] of Object.entries(schema.paths)) {
 if (!path.includes('/universes/')) continue;
 for (const method of ['get','post','put','patch','delete']) {
  const operation=operations[method]; if(!operation)continue;
  assert.ok(['retired','player-session-only','recovery-or-metadata','admission','tactical-or-quote','social-or-status','profile-or-tactical','caller-supplied-simulation','public','free-observation'].includes(operation['x-bot-category']),`${method} ${path} requires an explicit bot accounting classification`);
 }
}
console.log('Every versioned universe operation has a bot accounting classification.');

const missionOutcome = ajv.compile({ components: schema.components, $ref: '#/components/schemas/MissionOutcomePayload4' });
const harvestReport = { kind: 'Harvested', fleet: id, origin: id, destination: { type: 'Debris', coordinates: { galaxy: 1, system: 1, position: 1 }, field_identity: id }, cargo: { metal: '100000000', crystal: '200000000', deuterium: '300000000' }, ships: [{ ship_type: 'Recycler', count: '1' }], at: 1000 };
assert.ok(missionOutcome(harvestReport), 'historical harvest reports remain valid without a collected amount');
for (const metal of ['0', '9007199254740993']) {
 const harvested = { metal, crystal: '0', deuterium: '0' };
 assert.ok(missionOutcome({ ...harvestReport, harvested }));
 assert.ok(reportPreview({ kind: 'Harvested', cargo: harvestReport.cargo, harvested }));
}
assert.equal(missionOutcome({ ...harvestReport, harvested: null }), false);
assert.equal(reportPreview({ kind: 'Harvested', harvested: { metal: '-1', crystal: '0', deuterium: '0' } }), false);
console.log('Harvest reports preserve historical cargo and optionally record exact newly collected resources.');

const scanAction = ajv.compile({components:schema.components,$ref:'#/components/schemas/WorldAction4'});
assert.ok(scanAction({type:'ScanPlanet',source_moon:id,target_planet:id}));
assert.equal(scanAction({type:'ScanPlanet',source_moon:id,target_planet:{galaxy:1,system:1,position:1}}),false);
const phalanx = ajv.compile({components:schema.components,$ref:'#/components/schemas/PhalanxPayload4'});
const scanEndpoint={coordinates:{galaxy:1,system:1,position:8},kind:'Planet',body:id};
const scanPayload={kind:'Phalanx',observation:{version:'V1',report:{id,at:1000,source:{...scanEndpoint,kind:'Moon'},target:scanEndpoint,cost:'5000000000',rows:[]}}};
assert.ok(phalanx(scanPayload));
assert.equal(phalanx({...scanPayload,observation:{...scanPayload.observation,version:'V2'}}),false);
const missileRow={kind:'Missile',attacker:{id,name:'Historical'},source:scanEndpoint.coordinates,target:scanEndpoint,count:'7',deadline:{kind:'Impact',at:2000}};
const withRow=row=>({...scanPayload,observation:{version:'V1',report:{...scanPayload.observation.report,rows:[row]}}});
assert.ok(phalanx(withRow(missileRow)));
assert.equal(phalanx(withRow({...missileRow,private_fleet_id:id})),false);
assert.equal(phalanx(withRow({...missileRow,deadline:{kind:'Impact',at:2000,return_at:3000}})),false);
console.log('Paid phalanx commands bind stable IDs and versioned reports reject extra private fields.');
const reportAction = ajv.compile({components:schema.components,$ref:'#/components/schemas/WorldAction4'});
assert.ok(reportAction({type:'MarkReportsRead',reports:[id,id]}));
assert.ok(reportAction({type:'MarkReportRead',report:id}), 'existing clients retain single-report reads');
for (const reports of [[], ['invalid'], [id, 123]])
 assert.equal(reportAction({type:'MarkReportsRead',reports}),false);
assert.equal(reportAction({type:'MarkReportsRead',report:id}),false);
console.log('Bulk read commands require report IDs and retain single-report compatibility.');

const tutorialView = ajv.compile({components:schema.components,$ref:'#/components/schemas/TutorialView4'});
const opening = JSON.parse(readFileSync('contracts/fixtures/tutorial-opening.json','utf8'));
for (const phase of ['initial','completed']) assert.ok(tutorialView(opening[phase]), `${phase} tutorial projection: ${JSON.stringify(tutorialView.errors)}`);
assert.equal(opening.initial.enrolled,true);
assert.equal(opening.initial.recommended_objectives[0],'solar-1');
assert.equal(opening.completed.completed,true);
assert.equal(opening.completed.beginner,false);
assert.equal(opening.completed.receipts.length,31);
assert.equal(opening.completed.sites.length,2);
assert.ok(opening.completed.sites.every(s=>s.site.retired));
console.log('Opening and completed tutorial fixtures satisfy the generated contract.');
assert.ok(opening.initial.chapters.flatMap(c=>c.objectives).find(o=>o.id==='contact').next_action.ships.includes('LightFighter'));
const siteReports = JSON.parse(readFileSync('contracts/fixtures/site-encounter-http.json','utf8'));
const siteDetail = ajv.compile({components:schema.components,$ref:'#/components/schemas/BoundReport4'});
assert.ok(siteDetail(siteReports.detail), `SiteEncounter detail: ${JSON.stringify(siteDetail.errors)}`);
const siteInbox = ajv.compile({components:schema.components,$ref:'#/components/schemas/BoundReports4'});
assert.ok(siteInbox(siteReports.inbox), `SiteEncounter inbox: ${JSON.stringify(siteInbox.errors)}`);
assert.equal(siteReports.detail.data.header.preview.kind,'SiteEncounter');
assert.equal(siteReports.detail.data.header.preview.fleet,siteReports.detail.data.payload.fleet);
assert.equal(siteReports.detail.data.header.preview.site,siteReports.detail.data.payload.site);
assert.equal('battle' in siteReports.detail.data.header.preview,false);
console.log('Authenticated SiteEncounter inbox/detail fixtures preserve typed private identity and compact observations.');
const jumpAction = ajv.compile({components:schema.components,$ref:'#/components/schemas/WorldAction4'});
const jump = {type:'JumpShips',intent:{source:id,destination:id,ships:[{owner:id,ship_type:'SmallCargo',count:'7'}]},expected_terms_hash:'a'.repeat(64)};
assert.ok(jumpAction(jump));
assert.equal(jumpAction({...jump,intent:{...jump.intent,cargo:{metal:'1',crystal:'0',deuterium:'0'}}}),false);
const capability4=ajv.compile({components:schema.components,$ref:'#/components/schemas/CapabilityState4'});
assert.ok(capability4({capability:'JumpShips',enabled:true,reason:'Available'}));
console.log('Jump Gate commands exclude cargo and publish a recognized capability.');
