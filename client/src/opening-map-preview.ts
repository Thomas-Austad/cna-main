import {center,D,directions as mapDirections} from "./source-map-parser.ts";
import type { HotseatSideView } from "./hotseat-side-view-parser.js";
type Hex={id:string;sheet:string;terrain:string;settlement:string|null;coastal:boolean};
export type CrossingCost={status:"hypothetical"|"prohibited"|"unresolved";cp_quarters:number|null;reason:string};
export type RouteOption={route:"off-route"|"road"|"track"|"railroad";normal:CrossingCost;rainstorm:CrossingCost};
export type NearbyHex={destination:Hex;direction:string;features:string[];higher_hex:string|null;elevation:string;seam:boolean;base_terrain_cp:number|null;cost_status:string;route_options:RouteOption[];own_stack:StackReport;own_supply:DirectSupply;zoc_edge_status:string};
export type OpeningMapPreview={schema:string;viewer_side:string;unit_id:string;origin:Hex;mode:string;movement_allowance:number|null;route_mode:string;origin_stack:StackReport;origin_supply:DirectSupply;supply_tariff:SupplyTariff;origin_affordability:DirectAffordability;supply_trace:SupplyTrace;holding_box_counters:number;capability_flags:number;neighbors:NearbyHex[];execution_permitted:false;session_binding:{snapshot_digest:string;store_version:number}};
export type DirectSupply={hex_id:string;regular:Array<{inventory_id:string;fuel_points:number;ammo_points:number|null}>;dummy_count:number;known_fuel:number;known_ammo:number;unknown_ammo_count:number;trace_verified:false;expenditure_permitted:false};
export type SupplyTariff={fuel_per_land_charge:number|null;fuel_basis:string;ammo_half_points_defend:number|null;ammo_half_points_nonphasing_barrage:number|null;ammo_half_points_phasing_assault:number|null;ammo_half_points_phasing_barrage:number|null;ammo_basis:string;stage_spending_known:false;combat_commitment_known:false;expenditure_permitted:false};
export type ChargeEvidence={charge:number|null;status:string;sufficient_candidates:string[]};
export type DirectAffordability={fuel:ChargeEvidence;defend:ChargeEvidence;nonphasing_barrage:ChargeEvidence;phasing_assault:ChargeEvidence;phasing_barrage:ChargeEvidence;expenditure_permitted:false};
export type TraceStep={from:string;to:string;direction:string;features:string[];seam:boolean;route:"off-route"|"road"|"track";cp_quarters:number};
export type TracePath={cp_quarters:number;steps:TraceStep[]};
export type RoutedSupply={stock:DirectSupply;affordability:DirectAffordability;unit_to_dump:TracePath;dump_to_unit:TracePath};
export type ConditionalRoutes={status:string;candidates:RoutedSupply[]};
export type SupplyTrace={trace_mode:string;budget_cp_quarters:number|null;odd_cpa_rounding_unresolved:boolean;direction_basis:string;normal:ConditionalRoutes;rainstorm:ConditionalRoutes;trace_verified:false;expenditure_permitted:false};
const exact=(o:unknown,k:string[]):o is Record<string,unknown>=>!!o&&typeof o==="object"&&!Array.isArray(o)&&Object.keys(o).sort().join("|")===[...k].sort().join("|");
const hexId=(x:unknown)=>typeof x==="string"&&/^[ABCDEM][0-9]{4}$/.test(x);
const directions=["E","SE","SW","W","NW","NE"];
const terrain=["clear","gravel","salt-marsh","heavy-vegetation","rough","mountain","delta","desert","major-city","swamp","sea"];
const features=["coast","escarpment","major-river","minor-river","railroad","ridge","road","slope","track","unfinished-railroad","unfinished-road","wadi"];
const costs=["sea-not-land","conditional-terrain","unit-mode-unresolved","edge-or-route-conditional","terrain-only","source-cost-unresolved"];
function hex(h:unknown):h is Hex{return exact(h,["id","sheet","terrain","settlement","coastal"])&&hexId(h.id)&&typeof h.id==="string"&&h.sheet===h.id[0]&&typeof h.terrain==="string"&&terrain.includes(h.terrain)&&[null,"village","major-city","oasis","bir"].includes(h.settlement as string|null)&&typeof h.coastal==="boolean";}
const integer=(n:unknown)=>typeof n==="number"&&Number.isSafeInteger(n)&&n>=0;
export type StackRoot={unit_id:string;sp_lower:number;sp_upper:number;shell:boolean|null;quota:{slots:number;matched_lower:number;matched_upper:number}|null;possible_tiny:boolean;reason:string};
export type ZocInputs={combat_sp_lower:number;combat_sp_upper:number;raw_defence_lower:number;raw_defence_upper:number|null;cohesion_known:false;qualification:string;declaration_permitted:false};
export type StackReport={hex_id:string;terrain_ceiling:number|null;sp_lower:number;sp_upper:number;unknown_roots:number;confirmed_counters:number;counted_roots:number;attached_counters:number;discretionary_counters:number;possible_tiny:number;tiny_ceiling:number|null;tiny_status:string;unattached_motorisation_points:number;road_space_limit:number;road_occupancy_known:false;status:string;forced_exception_ceiling:null;roots:StackRoot[];zoc_inputs:ZocInputs};
function validateStack(value:unknown,h:Hex,snapshot:HotseatSideView){
  const units=snapshot.own.opening_toe??[], org=snapshot.own.opening_organisation?.dispositions;
  if(!org)throw new Error("Stack preview requires confirmed owner organisation");
  const local=units.map((r,i)=>({r,i})).filter(({r})=>r.recorded_location===h.id);
  const expectedRoots=local.filter(({i})=>org[i][1]===null).map(({r})=>r.unit_id).sort();
  const discretionary=local.filter(({r})=>[".free-location",".saharan-location",".city-location",".alexandria-location"].some(s=>r.requirement_id.endsWith(s))).length;
  const ceiling=h.terrain==="sea"?null:h.terrain==="major-city"?8:h.terrain==="mountain"?3:6;
  const unattached=(snapshot.own.unattached_motorisation_pools?.pools??[]).flatMap(p=>p.allocations??[]).filter(a=>a.location===h.id).reduce((n,a)=>n+a.points,0);
  if(!exact(value,["hex_id","terrain_ceiling","sp_lower","sp_upper","unknown_roots","confirmed_counters","counted_roots","attached_counters","discretionary_counters","possible_tiny","tiny_ceiling","tiny_status","unattached_motorisation_points","road_space_limit","road_occupancy_known","status","forced_exception_ceiling","roots","zoc_inputs"])||
    value.hex_id!==h.id||value.terrain_ceiling!==ceiling||value.confirmed_counters!==local.length||value.counted_roots!==expectedRoots.length||
    value.attached_counters!==local.length-expectedRoots.length||value.discretionary_counters!==discretionary||
    value.unattached_motorisation_points!==unattached||value.road_space_limit!==5||value.road_occupancy_known!==false||value.forced_exception_ceiling!==null||
    value.tiny_ceiling!==(h.terrain==="major-city"?null:5)||!Array.isArray(value.roots)||value.roots.length!==expectedRoots.length)throw new Error("Invalid own stack census");
  let lo=0,hi=0,unknown=0,tiny=0;const ids:string[]=[];
  for(const r of value.roots){
    if(!exact(r,["unit_id","sp_lower","sp_upper","shell","quota","possible_tiny","reason"])||typeof r.unit_id!=="string"||
       !integer(r.sp_lower)||!integer(r.sp_upper)||Number(r.sp_lower)>Number(r.sp_upper)||Number(r.sp_upper)>5||
       ![null,true,false].includes(r.shell as boolean|null)||typeof r.possible_tiny!=="boolean"||
       !["source-equivalent","empty-hq","shell-slot-source-unresolved","formation-shell","formation-full","formation-shell-unresolved","organisation-chart-unresolved","zero-company-printed-marker-unverified","single-brigade-equivalent","battalion-shell","battalion-full","battalion-shell-unresolved","equivalent-unresolved","garrison-marker-unverified","pure-aa-major-city","aa-site-or-zero-plus-unresolved","nonmotorised-zero-plus","formation-combat-component-unresolved"].includes(String(r.reason)))throw new Error("Invalid stack contribution");
    if(r.quota!==null&&(!exact(r.quota,["slots","matched_lower","matched_upper"])||!integer(r.quota.slots)||!integer(r.quota.matched_lower)||!integer(r.quota.matched_upper)||Number(r.quota.matched_lower)>Number(r.quota.matched_upper)||Number(r.quota.matched_upper)>Number(r.quota.slots)))throw new Error("Invalid shell quota");
    ids.push(r.unit_id);lo+=Number(r.sp_lower);hi+=Number(r.sp_upper);unknown+=r.sp_lower!==r.sp_upper?1:0;tiny+=r.possible_tiny?1:0;
  }
  const z=value.zoc_inputs;
  if(!exact(z,["combat_sp_lower","combat_sp_upper","raw_defence_lower","raw_defence_upper","cohesion_known","qualification","declaration_permitted"])||!integer(z.combat_sp_lower)||!integer(z.combat_sp_upper)||Number(z.combat_sp_lower)>Number(z.combat_sp_upper)||Number(z.combat_sp_lower)>lo||Number(z.combat_sp_upper)>expectedRoots.length*5||!integer(z.raw_defence_lower)||(z.raw_defence_upper!==null&&(!integer(z.raw_defence_upper)||Number(z.raw_defence_lower)>Number(z.raw_defence_upper)))||z.cohesion_known!==false||z.declaration_permitted!==false)throw Error("Invalid ZOC inputs");
  const qualification=Number(z.combat_sp_upper)<=1||(z.raw_defence_upper!==null&&Number(z.raw_defence_upper)<10)?"below-input-threshold":Number(z.combat_sp_lower)>1&&Number(z.raw_defence_lower)>=10?"cohesion-and-availability-unresolved":"threshold-input-unresolved";
  if(z.qualification!==qualification||(!local.length&&(z.combat_sp_upper!==0||z.raw_defence_upper!==0)))throw Error("Invalid ZOC qualification");
  const status=ceiling===null?"no-land-ceiling":lo>ceiling?(discretionary===local.length?"discretionary-over-ceiling":discretionary>0?"mixed-location-over-ceiling-review":lo===hi?"fixed-location-over-ceiling-exact-review":"fixed-location-over-ceiling-bounded-review"):hi>ceiling?"terrain-bound-unresolved":"within-terrain-bound";
  const tinyStatus=h.terrain==="major-city"?"no-major-city-limit":tiny>5?"printed-marker-count-unresolved":"within-upper-bound";
  if(JSON.stringify(ids.sort())!==JSON.stringify(expectedRoots)||value.sp_lower!==lo||value.sp_upper!==hi||value.unknown_roots!==unknown||value.possible_tiny!==tiny||value.status!==status||value.tiny_status!==tinyStatus)throw new Error("Invalid stack bounds");
}
function validateSupply(value:unknown,h:{id:string},snapshot:HotseatSideView){
  const expected=(snapshot.own.initial_supplies??[]).filter(r=>r.location===h.id&&r.kind==="regular-supply-unit").map(r=>({inventory_id:r.inventory_id,fuel_points:r.fuel_points,ammo_points:r.ammo_points as number|null}));
  for(const r of snapshot.own.opening_completion?.actual_state.unresolved_supply_rows??[]){
    if(r.location===h.id&&snapshot.viewer_side==="axis"&&r.source_pointer==="/abstractions/air_and_logistics/replaces/axis/supply/3"&&r.count===1)expected.push({inventory_id:"opening:axis:derna:partial:1",fuel_points:r.fuel_points,ammo_points:null});
  }
  const dummies=(snapshot.own.opening_dummy_supply_groups??[]).filter(r=>r.recorded_value===h.id).reduce((n,r)=>n+r.count,0);
  if(!exact(value,["hex_id","regular","dummy_count","known_fuel","known_ammo","unknown_ammo_count","trace_verified","expenditure_permitted"])||value.hex_id!==h.id||value.dummy_count!==dummies||value.trace_verified!==false||value.expenditure_permitted!==false||!Array.isArray(value.regular)||value.regular.length!==expected.length)throw Error("Invalid own supply candidates");
  const seen=new Set();
  for(const r of value.regular){
    if(!exact(r,["inventory_id","fuel_points","ammo_points"])||seen.has(r.inventory_id)||!expected.some(e=>e.inventory_id===r.inventory_id&&e.fuel_points===r.fuel_points&&e.ammo_points===r.ammo_points))throw Error("Invalid own supply inventory");
    seen.add(r.inventory_id);
  }
  if(value.known_fuel!==expected.reduce((n,r)=>n+r.fuel_points,0)||value.known_ammo!==expected.reduce((n,r)=>n+(r.ammo_points??0),0)||value.unknown_ammo_count!==expected.filter(r=>r.ammo_points===null).length)throw Error("Invalid own supply totals");
}
function validateTariff(value:unknown){
  if(!exact(value,["fuel_per_land_charge","fuel_basis","ammo_half_points_defend","ammo_half_points_nonphasing_barrage","ammo_half_points_phasing_assault","ammo_half_points_phasing_barrage","ammo_basis","stage_spending_known","combat_commitment_known","expenditure_permitted"])||value.expenditure_permitted!==false||value.stage_spending_known!==false||value.combat_commitment_known!==false)throw Error("Invalid supply tariff");
  const tariffs:Record<string,number|null>={"formation-components-unresolved":null,"immobile-no-land-charge":null,"current-strength-unresolved-or-zero":null,"tank-battalion":2,"tank-company":1,"foot-infantry":0,"motorisation-carrying-infantry-battalion":1,"gun-class-battalion":1,"gun-class-company":0,"gun-class-or-motorisation-unresolved":null,"recce-battalion":1,"recce-company":0,"fuel-class-or-transport-unresolved":null};
  if(typeof value.fuel_basis!=="string"||!Object.hasOwn(tariffs,value.fuel_basis)||value.fuel_per_land_charge!==tariffs[value.fuel_basis])throw Error("Invalid fuel tariff");
  const a=value.ammo_half_points_defend;
  if(![null,1,2].includes(a as number|null)||value.ammo_half_points_nonphasing_barrage!==(a===null?null:Number(a)*2)||value.ammo_half_points_phasing_assault!==(a===null?null:Number(a)*2)||value.ammo_half_points_phasing_barrage!==(a===null?null:Number(a)*4)||(a===null?!["formation-components-unresolved","current-strength-unresolved-or-zero","counter-equivalent-unresolved","combat-role-unresolved"].includes(String(value.ammo_basis)):value.ammo_basis!=="conditional-committed-counter"))throw Error("Invalid ammunition tariff");
}
function validateAffordability(value:unknown,stock:DirectSupply,tariff:SupplyTariff){
  if(!exact(value,["fuel","defend","nonphasing_barrage","phasing_assault","phasing_barrage","expenditure_permitted"])||value.expenditure_permitted!==false)throw Error("Invalid supply affordability");
  for(const [key,raw,ammo] of [["fuel",tariff.fuel_per_land_charge,false],["defend",tariff.ammo_half_points_defend,true],["nonphasing_barrage",tariff.ammo_half_points_nonphasing_barrage,true],["phasing_assault",tariff.ammo_half_points_phasing_assault,true],["phasing_barrage",tariff.ammo_half_points_phasing_barrage,true]] as const){
    const charge=raw===null?null:ammo?Math.ceil(raw/2):raw;
    const ids=charge===null||charge===0?[]:stock.regular.filter(r=>ammo?r.ammo_points!==null&&r.ammo_points>=charge:r.fuel_points>=charge).map(r=>r.inventory_id);
    const status=charge===null?"charge-unresolved":charge===0?"zero-charge":ids.length?"confirmed-individually-sufficient-candidate":ammo&&stock.unknown_ammo_count>0?"unknown-ammunition-no-known-sufficient-candidate":"no-known-sufficient-direct-candidate";
    const row=value[key];
    if(!exact(row,["charge","status","sufficient_candidates"])||row.charge!==charge||row.status!==status||!Array.isArray(row.sufficient_candidates)||JSON.stringify([...row.sufficient_candidates].sort())!==JSON.stringify(ids.sort()))throw Error("Invalid direct charge evidence");
  }
}
function validateTrace(value:unknown,snapshot:HotseatSideView,origin:string,allowance:number|null,routeMode:string,tariff:SupplyTariff){
  const modes=["foot-infantry","medium-truck","immobile-cpa-unresolved","cpa-unresolved","formation-or-strength-unresolved","partial-transport-unresolved","unit-class-unresolved"];
  const budget=allowance!==null&&allowance>0&&allowance*2<=200?allowance*2:null;
  if(!exact(value,["trace_mode","budget_cp_quarters","odd_cpa_rounding_unresolved","direction_basis","normal","rainstorm","trace_verified","expenditure_permitted"])||!modes.includes(String(value.trace_mode))||value.budget_cp_quarters!==budget||value.odd_cpa_rounding_unresolved!==(allowance!==null&&allowance%2!==0)||value.direction_basis!=="each-direction-independently-within-exact-half-cpa"||value.trace_verified!==false||value.expenditure_permitted!==false)throw Error("Invalid supply trace inputs");
  const resolved=value.trace_mode==="foot-infantry"||value.trace_mode==="medium-truck";
  if((resolved&&budget===null)||(routeMode==="immobile"&&value.trace_mode!=="immobile-cpa-unresolved")||(value.trace_mode==="foot-infantry"&&routeMode!=="foot"&&routeMode!=="unresolved-partial-attachment"))throw Error("Invalid supply trace mode");
  function path(p:unknown,from:string,to:string){
    if(!exact(p,["cp_quarters","steps"])||!integer(p.cp_quarters)||Number(p.cp_quarters)<=0||budget===null||Number(p.cp_quarters)>budget||!Array.isArray(p.steps)||p.steps.length<1||p.steps.length>budget)throw Error("Invalid trace path");
    let pos=from,total=0;const visited=new Set([from]);
    for(const s of p.steps){
      if(!exact(s,["from","to","direction","features","seam","route","cp_quarters"])||s.from!==pos||typeof s.to!=="string"||!hexId(s.to)||visited.has(s.to)||!directions.includes(String(s.direction))||!Array.isArray(s.features)||new Set(s.features).size!==s.features.length||s.features.some(f=>!features.includes(f))||s.seam!==(pos[0]!==s.to[0])||!["off-route","road","track"].includes(String(s.route))||(s.route==="road"&&!s.features.includes("road"))||(s.route==="track"&&!s.features.includes("track")&&!s.features.includes("unfinished-road"))||!integer(s.cp_quarters)||Number(s.cp_quarters)<=0)throw Error("Invalid trace step");
      if(s.seam){if(pos[0]==="M"||s.to[0]==="M"||Math.abs(pos.charCodeAt(0)-s.to.charCodeAt(0))!==1)throw Error("Invalid trace seam");}
      else{const [x,y]=center(pos),[xx,yy]=center(s.to),[dx,dy]=mapDirections[String(s.direction)];if(Math.abs(xx-x-dx*D)>1e-6||Math.abs(yy-y-dy*D)>1e-6)throw Error("Nonadjacent trace step");}
      total+=Number(s.cp_quarters);pos=s.to;visited.add(pos);
    }
    if(pos!==to||total!==p.cp_quarters)throw Error("Trace path endpoint or cost differs");
  }
  for(const weather of [value.normal,value.rainstorm]){
    if(!exact(weather,["status","candidates"])||!Array.isArray(weather.candidates)||weather.candidates.length>(snapshot.own.opening_logistics?.regular_supply_count??37))throw Error("Invalid trace candidate list");
    if(weather.status!==(resolved?weather.candidates.length?"conditional-geometry-candidates":"no-known-bidirectional-geometry-candidate":"trace-input-unresolved")||(!resolved&&weather.candidates.length))throw Error("Invalid trace candidate status");
    const endpoints=new Set();
    for(const c of weather.candidates){
      if(!exact(c,["stock","affordability","unit_to_dump","dump_to_unit"])||!c.stock||typeof c.stock!=="object"||!("hex_id" in c.stock)||typeof c.stock.hex_id!=="string"||!hexId(c.stock.hex_id)||c.stock.hex_id===origin||endpoints.has(c.stock.hex_id))throw Error("Invalid routed supply endpoint");
      validateSupply(c.stock,{id:c.stock.hex_id},snapshot);validateAffordability(c.affordability,c.stock as DirectSupply,tariff);
      if(!(c.stock as DirectSupply).regular.length)throw Error("No real supply candidate");
      endpoints.add(c.stock.hex_id);path(c.unit_to_dump,origin,c.stock.hex_id);path(c.dump_to_unit,c.stock.hex_id,origin);
    }
  }
}
export function parseOpeningMapPreview(value:unknown,snapshot:HotseatSideView,unit:string):OpeningMapPreview{
  if(!("session_binding" in snapshot)||!snapshot.session_binding)throw new Error("No live session");
  const binding=snapshot.session_binding, row=snapshot.own.opening_toe?.find(r=>r.unit_id===unit);
  const idx=snapshot.own.opening_toe?.findIndex(r=>r.unit_id===unit)??-1;
  const cap=snapshot.own.opening_capabilities?.[idx];
  if(!exact(value,["schema","viewer_side","unit_id","origin","mode","movement_allowance","route_mode","origin_stack","origin_supply","supply_tariff","origin_affordability","supply_trace","holding_box_counters","capability_flags","neighbors","execution_permitted","session_binding"])||
    value.schema!=="cna-opening-map-preview/v6"||value.viewer_side!==snapshot.viewer_side||value.unit_id!==unit||value.execution_permitted!==false||
    !row||!cap||!hex(value.origin)||value.origin.id!==row.recorded_location||
    !exact(value.session_binding,Object.keys(binding))||Object.entries(binding).some(([k,v])=>(value.session_binding as Record<string,unknown>)[k]!==v)||
    value.movement_allowance!==cap[3]||value.capability_flags!==cap[5]||!["foot","motorised","unresolved"].includes(String(value.mode))||
    !["foot","motorised","unresolved","immobile","unresolved-partial-attachment"].includes(String(value.route_mode))||
    (value.route_mode==="immobile")!==!!(cap[5]&64)||(value.route_mode==="motorised"&&value.mode!=="motorised")||(value.route_mode==="foot"&&value.mode!=="foot")||(value.route_mode==="unresolved-partial-attachment"&&value.mode!=="foot")||
    (cap[5]&(2|4|8))!==0||(value.mode==="motorised"&&!(cap[5]&128))||
    !Array.isArray(value.neighbors)||value.neighbors.length>6) throw new Error("Invalid or stale nearby preview");
  if(value.holding_box_counters!==(snapshot.own.opening_unit_registry?.holding_box_units??0))throw new Error("Invalid holding-box census");
  validateStack(value.origin_stack,value.origin,snapshot);
  validateSupply(value.origin_supply,value.origin,snapshot);validateTariff(value.supply_tariff);validateAffordability(value.origin_affordability,value.origin_supply as DirectSupply,value.supply_tariff as SupplyTariff);
  const attached=(snapshot.own.first_line_truck_splits??[]).some(split=>split.choices.find(c=>c.value===split.recorded_value)?.allocations.some(a=>a.unit_id===unit&&a.motorisation_points>0))||
    (snapshot.own.opening_motorisation??[]).some(r=>r.confirmed&&r.unit_id===unit&&r.attached_points>0)||
    [...(snapshot.own.opening_motorisation_distributions??[]),...(snapshot.own.remaining_motorisation_distributions??[])].some(r=>r.allocations?.some(a=>a.unit_id===unit&&a.attached_points>0));
  if(value.mode==="foot"&&value.route_mode!==(attached?"unresolved-partial-attachment":"foot"))throw new Error("Invalid partial transport route mode");
  validateTrace(value.supply_trace,snapshot,value.origin.id,cap[3],String(value.route_mode),value.supply_tariff as SupplyTariff);
  const seen=new Set(), dirs=new Set();
  for(const r of value.neighbors){
    if(!exact(r,["destination","direction","features","higher_hex","elevation","seam","base_terrain_cp","cost_status","route_options","own_stack","own_supply","zoc_edge_status"])||
       !hex(r.destination)||r.destination.id===value.origin.id||seen.has(r.destination.id)||!directions.includes(String(r.direction))||dirs.has(r.direction)||
       !Array.isArray(r.features)||new Set(r.features).size!==r.features.length||r.features.some(f=>!features.includes(f))||
       ![null,value.origin.id,r.destination.id].includes(r.higher_hex as string|null)||
       r.elevation!==(r.higher_hex===null?"none":r.higher_hex===r.destination.id?"up":"down")||
       r.seam!==(r.destination.sheet!==value.origin.sheet)||(r.seam&&(r.destination.sheet==="M"||value.origin.sheet==="M"))||
       !costs.includes(String(r.cost_status))||(r.cost_status==="terrain-only"?(typeof r.base_terrain_cp!=="number"||!Number.isFinite(r.base_terrain_cp)||r.base_terrain_cp<=0||value.mode==="unresolved"||r.features.length!==0):r.base_terrain_cp!==null))
       throw new Error("Invalid nearby hex projection");
    validateStack(r.own_stack,r.destination,snapshot);validateSupply(r.own_supply,r.destination,snapshot);
    const zocEdge=r.destination.terrain==="sea"||r.features.includes("major-river")||r.features.includes("escarpment")?"source-edge-blocked":"entry-eligibility-unresolved";
    if(r.zoc_edge_status!==zocEdge)throw Error("Invalid ZOC edge evidence");
    const expectedRoutes=["off-route",...(r.features.includes("road")?["road"]:[]),...(r.features.includes("track")||r.features.includes("unfinished-road")?["track"]:[]),...(r.features.includes("railroad")?["railroad"]:[])];
    if(!Array.isArray(r.route_options)||r.route_options.length!==expectedRoutes.length)throw new Error("Invalid route option count");
    const reasons=["terrain-and-edge-only","sea-not-land","immobile-counter","partial-motorisation-mixed-mode","unit-mode-unresolved","motorised-up-escarpment","route-endpoint-unverified","rail-construction-unverified","coastal-edge-rule-unresolved","salt-marsh-vehicle-route-conflict","salt-marsh-off-route-vehicle","swamp-road-or-rail-only","rainstorm-wadi-needs-road-or-rail","motorised-major-river-needs-road-or-rail","foot-major-river-source-conflict","terrain-cost-unresolved","motorised-road-down-escarpment-unresolved","elevation-unresolved","motorised-down-escarpment-needs-track","foot-major-river-rail-cost-unresolved","edge-cost-unresolved","rainstorm-not-applicable-malta","rainstorm-river-needs-road-or-rail","rainstorm-delta-vehicle-needs-road-or-rail","motorised-vehicle-class-unverified"];
    for(const [i,opt] of r.route_options.entries()){
      if(!exact(opt,["route","normal","rainstorm"])||opt.route!==expectedRoutes[i])throw new Error("Invalid route option");
      for(const c of [opt.normal,opt.rainstorm]){
        if(!exact(c,["status","cp_quarters","reason"])||!["hypothetical","prohibited","unresolved"].includes(String(c.status))||!reasons.includes(String(c.reason))||
          (c.status==="hypothetical"?typeof c.cp_quarters!=="number"||!Number.isSafeInteger(c.cp_quarters)||c.cp_quarters<=0||c.reason!=="terrain-and-edge-only"||!["foot","motorised"].includes(String(value.route_mode)):c.cp_quarters!==null||c.reason==="terrain-and-edge-only"))
          throw new Error("Invalid hypothetical crossing cost");
        if(value.route_mode==="motorised"&&r.features.includes("escarpment")&&r.elevation==="up"&&c.status!=="prohibited")throw new Error("Motorised uphill escarpment is prohibited");
      }
    }
    seen.add(r.destination.id);dirs.add(r.direction);
  }
  return value as unknown as OpeningMapPreview;
}
