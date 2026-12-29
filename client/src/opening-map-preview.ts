import type { HotseatSideView } from "./hotseat-side-view-parser.js";
type Hex={id:string;sheet:string;terrain:string;settlement:string|null;coastal:boolean};
export type CrossingCost={status:"hypothetical"|"prohibited"|"unresolved";cp_quarters:number|null;reason:string};
export type RouteOption={route:"off-route"|"road"|"track"|"railroad";normal:CrossingCost;rainstorm:CrossingCost};
export type NearbyHex={destination:Hex;direction:string;features:string[];higher_hex:string|null;elevation:string;seam:boolean;base_terrain_cp:number|null;cost_status:string;route_options:RouteOption[]};
export type OpeningMapPreview={schema:string;viewer_side:string;unit_id:string;origin:Hex;mode:string;movement_allowance:number|null;route_mode:string;capability_flags:number;neighbors:NearbyHex[];execution_permitted:false;session_binding:{snapshot_digest:string;store_version:number}};
const exact=(o:unknown,k:string[]):o is Record<string,unknown>=>!!o&&typeof o==="object"&&!Array.isArray(o)&&Object.keys(o).sort().join("|")===[...k].sort().join("|");
const hexId=(x:unknown)=>typeof x==="string"&&/^[ABCDEM][0-9]{4}$/.test(x);
const directions=["E","SE","SW","W","NW","NE"];
const terrain=["clear","gravel","salt-marsh","heavy-vegetation","rough","mountain","delta","desert","major-city","swamp","sea"];
const features=["coast","escarpment","major-river","minor-river","railroad","ridge","road","slope","track","unfinished-railroad","unfinished-road","wadi"];
const costs=["sea-not-land","conditional-terrain","unit-mode-unresolved","edge-or-route-conditional","terrain-only","source-cost-unresolved"];
function hex(h:unknown):h is Hex{return exact(h,["id","sheet","terrain","settlement","coastal"])&&hexId(h.id)&&typeof h.id==="string"&&h.sheet===h.id[0]&&typeof h.terrain==="string"&&terrain.includes(h.terrain)&&[null,"village","major-city","oasis","bir"].includes(h.settlement as string|null)&&typeof h.coastal==="boolean";}
export function parseOpeningMapPreview(value:unknown,snapshot:HotseatSideView,unit:string):OpeningMapPreview{
  if(!("session_binding" in snapshot)||!snapshot.session_binding)throw new Error("No live session");
  const binding=snapshot.session_binding, row=snapshot.own.opening_toe?.find(r=>r.unit_id===unit);
  const idx=snapshot.own.opening_toe?.findIndex(r=>r.unit_id===unit)??-1;
  const cap=snapshot.own.opening_capabilities?.[idx];
  if(!exact(value,["schema","viewer_side","unit_id","origin","mode","movement_allowance","route_mode","capability_flags","neighbors","execution_permitted","session_binding"])||
    value.schema!=="cna-opening-map-preview/v2"||value.viewer_side!==snapshot.viewer_side||value.unit_id!==unit||value.execution_permitted!==false||
    !row||!cap||!hex(value.origin)||value.origin.id!==row.recorded_location||
    !exact(value.session_binding,Object.keys(binding))||Object.entries(binding).some(([k,v])=>(value.session_binding as Record<string,unknown>)[k]!==v)||
    value.movement_allowance!==cap[3]||value.capability_flags!==cap[5]||!["foot","motorised","unresolved"].includes(String(value.mode))||
    !["foot","motorised","unresolved","immobile","unresolved-partial-attachment"].includes(String(value.route_mode))||
    (value.route_mode==="immobile")!==!!(cap[5]&64)||(value.route_mode==="motorised"&&value.mode!=="motorised")||(value.route_mode==="foot"&&value.mode!=="foot")||(value.route_mode==="unresolved-partial-attachment"&&value.mode!=="foot")||
    (cap[5]&(2|4|8))!==0||(value.mode==="motorised"&&!(cap[5]&128))||
    !Array.isArray(value.neighbors)||value.neighbors.length>6) throw new Error("Invalid or stale nearby preview");
  const attached=(snapshot.own.first_line_truck_splits??[]).some(split=>split.choices.find(c=>c.value===split.recorded_value)?.allocations.some(a=>a.unit_id===unit&&a.motorisation_points>0))||
    (snapshot.own.opening_motorisation??[]).some(r=>r.confirmed&&r.unit_id===unit&&r.attached_points>0)||
    [...(snapshot.own.opening_motorisation_distributions??[]),...(snapshot.own.remaining_motorisation_distributions??[])].some(r=>r.allocations?.some(a=>a.unit_id===unit&&a.attached_points>0));
  if(value.mode==="foot"&&value.route_mode!==(attached?"unresolved-partial-attachment":"foot"))throw new Error("Invalid partial transport route mode");
  const seen=new Set(), dirs=new Set();
  for(const r of value.neighbors){
    if(!exact(r,["destination","direction","features","higher_hex","elevation","seam","base_terrain_cp","cost_status","route_options"])||
       !hex(r.destination)||r.destination.id===value.origin.id||seen.has(r.destination.id)||!directions.includes(String(r.direction))||dirs.has(r.direction)||
       !Array.isArray(r.features)||new Set(r.features).size!==r.features.length||r.features.some(f=>!features.includes(f))||
       ![null,value.origin.id,r.destination.id].includes(r.higher_hex as string|null)||
       r.elevation!==(r.higher_hex===null?"none":r.higher_hex===r.destination.id?"up":"down")||
       r.seam!==(r.destination.sheet!==value.origin.sheet)||(r.seam&&(r.destination.sheet==="M"||value.origin.sheet==="M"))||
       !costs.includes(String(r.cost_status))||(r.cost_status==="terrain-only"?(typeof r.base_terrain_cp!=="number"||!Number.isFinite(r.base_terrain_cp)||r.base_terrain_cp<=0||value.mode==="unresolved"||r.features.length!==0):r.base_terrain_cp!==null))
       throw new Error("Invalid nearby hex projection");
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
