import type { HotseatSideView } from "./hotseat-side-view-parser.js";
type Hex={id:string;sheet:string;terrain:string;settlement:string|null;coastal:boolean};
export type NearbyHex={destination:Hex;direction:string;features:string[];higher_hex:string|null;elevation:string;seam:boolean;base_terrain_cp:number|null;cost_status:string};
export type OpeningMapPreview={schema:string;viewer_side:string;unit_id:string;origin:Hex;mode:string;movement_allowance:number|null;capability_flags:number;neighbors:NearbyHex[];execution_permitted:false;session_binding:{snapshot_digest:string;store_version:number}};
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
  if(!exact(value,["schema","viewer_side","unit_id","origin","mode","movement_allowance","capability_flags","neighbors","execution_permitted","session_binding"])||
    value.schema!=="cna-opening-map-preview/v1"||value.viewer_side!==snapshot.viewer_side||value.unit_id!==unit||value.execution_permitted!==false||
    !row||!cap||!hex(value.origin)||value.origin.id!==row.recorded_location||
    !exact(value.session_binding,Object.keys(binding))||Object.entries(binding).some(([k,v])=>(value.session_binding as Record<string,unknown>)[k]!==v)||
    value.movement_allowance!==cap[3]||value.capability_flags!==cap[5]||!["foot","motorised","unresolved"].includes(String(value.mode))||
    (cap[5]&(2|4|8))!==0||(value.mode==="motorised"&&!(cap[5]&128))||
    !Array.isArray(value.neighbors)||value.neighbors.length>6) throw new Error("Invalid or stale nearby preview");
  const seen=new Set(), dirs=new Set();
  for(const r of value.neighbors){
    if(!exact(r,["destination","direction","features","higher_hex","elevation","seam","base_terrain_cp","cost_status"])||
       !hex(r.destination)||r.destination.id===value.origin.id||seen.has(r.destination.id)||!directions.includes(String(r.direction))||dirs.has(r.direction)||
       !Array.isArray(r.features)||new Set(r.features).size!==r.features.length||r.features.some(f=>!features.includes(f))||
       ![null,value.origin.id,r.destination.id].includes(r.higher_hex as string|null)||
       r.elevation!==(r.higher_hex===null?"none":r.higher_hex===r.destination.id?"up":"down")||
       r.seam!==(r.destination.sheet!==value.origin.sheet)||(r.seam&&(r.destination.sheet==="M"||value.origin.sheet==="M"))||
       !costs.includes(String(r.cost_status))||(r.cost_status==="terrain-only"?(typeof r.base_terrain_cp!=="number"||!Number.isFinite(r.base_terrain_cp)||r.base_terrain_cp<=0||value.mode==="unresolved"||r.features.length!==0):r.base_terrain_cp!==null))
       throw new Error("Invalid nearby hex projection");
    seen.add(r.destination.id);dirs.add(r.direction);
  }
  return value as unknown as OpeningMapPreview;
}
