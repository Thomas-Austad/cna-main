import type { HotseatSideView } from "./hotseat-side-view-parser.js";
type Hex={id:string;sheet:string;terrain:string;settlement:string|null;coastal:boolean};
export type CrossingCost={status:"hypothetical"|"prohibited"|"unresolved";cp_quarters:number|null;reason:string};
export type RouteOption={route:"off-route"|"road"|"track"|"railroad";normal:CrossingCost;rainstorm:CrossingCost};
export type NearbyHex={destination:Hex;direction:string;features:string[];higher_hex:string|null;elevation:string;seam:boolean;base_terrain_cp:number|null;cost_status:string;route_options:RouteOption[];own_stack:StackReport};
export type OpeningMapPreview={schema:string;viewer_side:string;unit_id:string;origin:Hex;mode:string;movement_allowance:number|null;route_mode:string;origin_stack:StackReport;holding_box_counters:number;capability_flags:number;neighbors:NearbyHex[];execution_permitted:false;session_binding:{snapshot_digest:string;store_version:number}};
const exact=(o:unknown,k:string[]):o is Record<string,unknown>=>!!o&&typeof o==="object"&&!Array.isArray(o)&&Object.keys(o).sort().join("|")===[...k].sort().join("|");
const hexId=(x:unknown)=>typeof x==="string"&&/^[ABCDEM][0-9]{4}$/.test(x);
const directions=["E","SE","SW","W","NW","NE"];
const terrain=["clear","gravel","salt-marsh","heavy-vegetation","rough","mountain","delta","desert","major-city","swamp","sea"];
const features=["coast","escarpment","major-river","minor-river","railroad","ridge","road","slope","track","unfinished-railroad","unfinished-road","wadi"];
const costs=["sea-not-land","conditional-terrain","unit-mode-unresolved","edge-or-route-conditional","terrain-only","source-cost-unresolved"];
function hex(h:unknown):h is Hex{return exact(h,["id","sheet","terrain","settlement","coastal"])&&hexId(h.id)&&typeof h.id==="string"&&h.sheet===h.id[0]&&typeof h.terrain==="string"&&terrain.includes(h.terrain)&&[null,"village","major-city","oasis","bir"].includes(h.settlement as string|null)&&typeof h.coastal==="boolean";}
const integer=(n:unknown)=>typeof n==="number"&&Number.isSafeInteger(n)&&n>=0;
export type StackRoot={unit_id:string;sp_lower:number;sp_upper:number;shell:boolean|null;quota:{slots:number;matched_lower:number;matched_upper:number}|null;possible_tiny:boolean;reason:string};
export type StackReport={hex_id:string;terrain_ceiling:number|null;sp_lower:number;sp_upper:number;unknown_roots:number;confirmed_counters:number;counted_roots:number;attached_counters:number;discretionary_counters:number;possible_tiny:number;tiny_ceiling:number|null;tiny_status:string;unattached_motorisation_points:number;road_space_limit:number;road_occupancy_known:false;status:string;forced_exception_ceiling:null;roots:StackRoot[]};
function validateStack(value:unknown,h:Hex,snapshot:HotseatSideView){
  const units=snapshot.own.opening_toe??[], org=snapshot.own.opening_organisation?.dispositions;
  if(!org)throw new Error("Stack preview requires confirmed owner organisation");
  const local=units.map((r,i)=>({r,i})).filter(({r})=>r.recorded_location===h.id);
  const expectedRoots=local.filter(({i})=>org[i][1]===null).map(({r})=>r.unit_id).sort();
  const discretionary=local.filter(({r})=>[".free-location",".saharan-location",".city-location",".alexandria-location"].some(s=>r.requirement_id.endsWith(s))).length;
  const ceiling=h.terrain==="sea"?null:h.terrain==="major-city"?8:h.terrain==="mountain"?3:6;
  const unattached=(snapshot.own.unattached_motorisation_pools?.pools??[]).flatMap(p=>p.allocations??[]).filter(a=>a.location===h.id).reduce((n,a)=>n+a.points,0);
  if(!exact(value,["hex_id","terrain_ceiling","sp_lower","sp_upper","unknown_roots","confirmed_counters","counted_roots","attached_counters","discretionary_counters","possible_tiny","tiny_ceiling","tiny_status","unattached_motorisation_points","road_space_limit","road_occupancy_known","status","forced_exception_ceiling","roots"])||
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
  const status=ceiling===null?"no-land-ceiling":lo>ceiling?(discretionary===local.length?"discretionary-over-ceiling":discretionary>0?"mixed-location-over-ceiling-review":lo===hi?"fixed-location-over-ceiling-exact-review":"fixed-location-over-ceiling-bounded-review"):hi>ceiling?"terrain-bound-unresolved":"within-terrain-bound";
  const tinyStatus=h.terrain==="major-city"?"no-major-city-limit":tiny>5?"printed-marker-count-unresolved":"within-upper-bound";
  if(JSON.stringify(ids.sort())!==JSON.stringify(expectedRoots)||value.sp_lower!==lo||value.sp_upper!==hi||value.unknown_roots!==unknown||value.possible_tiny!==tiny||value.status!==status||value.tiny_status!==tinyStatus)throw new Error("Invalid stack bounds");
}
export function parseOpeningMapPreview(value:unknown,snapshot:HotseatSideView,unit:string):OpeningMapPreview{
  if(!("session_binding" in snapshot)||!snapshot.session_binding)throw new Error("No live session");
  const binding=snapshot.session_binding, row=snapshot.own.opening_toe?.find(r=>r.unit_id===unit);
  const idx=snapshot.own.opening_toe?.findIndex(r=>r.unit_id===unit)??-1;
  const cap=snapshot.own.opening_capabilities?.[idx];
  if(!exact(value,["schema","viewer_side","unit_id","origin","mode","movement_allowance","route_mode","origin_stack","holding_box_counters","capability_flags","neighbors","execution_permitted","session_binding"])||
    value.schema!=="cna-opening-map-preview/v3"||value.viewer_side!==snapshot.viewer_side||value.unit_id!==unit||value.execution_permitted!==false||
    !row||!cap||!hex(value.origin)||value.origin.id!==row.recorded_location||
    !exact(value.session_binding,Object.keys(binding))||Object.entries(binding).some(([k,v])=>(value.session_binding as Record<string,unknown>)[k]!==v)||
    value.movement_allowance!==cap[3]||value.capability_flags!==cap[5]||!["foot","motorised","unresolved"].includes(String(value.mode))||
    !["foot","motorised","unresolved","immobile","unresolved-partial-attachment"].includes(String(value.route_mode))||
    (value.route_mode==="immobile")!==!!(cap[5]&64)||(value.route_mode==="motorised"&&value.mode!=="motorised")||(value.route_mode==="foot"&&value.mode!=="foot")||(value.route_mode==="unresolved-partial-attachment"&&value.mode!=="foot")||
    (cap[5]&(2|4|8))!==0||(value.mode==="motorised"&&!(cap[5]&128))||
    !Array.isArray(value.neighbors)||value.neighbors.length>6) throw new Error("Invalid or stale nearby preview");
  if(value.holding_box_counters!==(snapshot.own.opening_unit_registry?.holding_box_units??0))throw new Error("Invalid holding-box census");
  validateStack(value.origin_stack,value.origin,snapshot);
  const attached=(snapshot.own.first_line_truck_splits??[]).some(split=>split.choices.find(c=>c.value===split.recorded_value)?.allocations.some(a=>a.unit_id===unit&&a.motorisation_points>0))||
    (snapshot.own.opening_motorisation??[]).some(r=>r.confirmed&&r.unit_id===unit&&r.attached_points>0)||
    [...(snapshot.own.opening_motorisation_distributions??[]),...(snapshot.own.remaining_motorisation_distributions??[])].some(r=>r.allocations?.some(a=>a.unit_id===unit&&a.attached_points>0));
  if(value.mode==="foot"&&value.route_mode!==(attached?"unresolved-partial-attachment":"foot"))throw new Error("Invalid partial transport route mode");
  const seen=new Set(), dirs=new Set();
  for(const r of value.neighbors){
    if(!exact(r,["destination","direction","features","higher_hex","elevation","seam","base_terrain_cp","cost_status","route_options","own_stack"])||
       !hex(r.destination)||r.destination.id===value.origin.id||seen.has(r.destination.id)||!directions.includes(String(r.direction))||dirs.has(r.direction)||
       !Array.isArray(r.features)||new Set(r.features).size!==r.features.length||r.features.some(f=>!features.includes(f))||
       ![null,value.origin.id,r.destination.id].includes(r.higher_hex as string|null)||
       r.elevation!==(r.higher_hex===null?"none":r.higher_hex===r.destination.id?"up":"down")||
       r.seam!==(r.destination.sheet!==value.origin.sheet)||(r.seam&&(r.destination.sheet==="M"||value.origin.sheet==="M"))||
       !costs.includes(String(r.cost_status))||(r.cost_status==="terrain-only"?(typeof r.base_terrain_cp!=="number"||!Number.isFinite(r.base_terrain_cp)||r.base_terrain_cp<=0||value.mode==="unresolved"||r.features.length!==0):r.base_terrain_cp!==null))
       throw new Error("Invalid nearby hex projection");
    validateStack(r.own_stack,r.destination,snapshot);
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
