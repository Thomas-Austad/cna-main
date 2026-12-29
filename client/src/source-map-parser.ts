import type {HotseatSideView as HotseatSideViewSnapshot} from "./hotseat-side-view-parser";
type Cell={id:string;sheet:string;terrain:string;settlement:string|null;coastal:boolean};
type Edge={from:string;to:string;direction:string;features:string[];higher_hex:string|null;seam:boolean};
type Boundary={hex:string;direction:string;features:string[];up:string|null};
export type Sheet={schema:string;sheet:string;odd_rows_shift:string;viewer_side:string;cells:Cell[];edges:Edge[];boundaries:Boundary[];execution_permitted:false;session_binding:unknown};
export const colors:Record<string,string>={clear:"#e4d0a5",gravel:"#c8b487","salt-marsh":"#a6c2ae","heavy-vegetation":"#789263",rough:"#b99572",mountain:"#8d786d",delta:"#98b77a",desert:"#efd99e","major-city":"#b8b6b1",swamp:"#729a88",sea:"#8cb9d0"};
export const directions:Record<string,[number,number]>={E:[1,0],SE:[.5,Math.sqrt(3)/2],SW:[-.5,Math.sqrt(3)/2],W:[-1,0],NW:[-.5,-Math.sqrt(3)/2],NE:[.5,-Math.sqrt(3)/2]};
const features=["coast","escarpment","major-river","minor-river","railroad","ridge","road","slope","track","unfinished-railroad","unfinished-road","wadi"];
export const R=16,D=R*Math.sqrt(3);
export function center(id:string):[number,number]{
  const row=Number(id.slice(1,3)),col=Number(id.slice(3));
  return [D*(col+(row%2===0?.5:0)), -1.5*R*row];
}
export const polygon=Array.from({length:6},(_,i)=>{const a=(i*60-90)*Math.PI/180;return [R*Math.cos(a),R*Math.sin(a)].join(",")}).join(" ");
export const same=(a:unknown,b:unknown)=> !!a&&!!b&&typeof a==="object"&&typeof b==="object"&&Object.keys(a).sort().join()===Object.keys(b).sort().join()&&Object.entries(a).every(([k,v])=>(b as Record<string,unknown>)[k]===v);
function keys(v:unknown,expected:string[]):boolean{return !!v&&typeof v==="object"&&!Array.isArray(v)&&Object.keys(v).sort().join()===expected.sort().join()}
export function parseMap(raw:unknown,snapshot:HotseatSideViewSnapshot,sheet:string):Sheet{
  if(!raw||typeof raw!=="object"||!("session_binding" in snapshot))throw Error("Invalid map");
  const m=raw as Sheet;
  if(!keys(m,["schema","sheet","odd_rows_shift","viewer_side","cells","edges","boundaries","execution_permitted","session_binding"])||m.schema!=="cna-source-map-sheet/v1"||m.sheet!==sheet||m.odd_rows_shift!=="west"||m.viewer_side!==snapshot.viewer_side||!same(m.session_binding,snapshot.session_binding)||m.execution_permitted!==false||!Array.isArray(m.cells)||m.cells.length===0||m.cells.length>2100||!Array.isArray(m.edges)||!Array.isArray(m.boundaries))throw Error("Map binding or schema differs");
  const ids=new Set<string>();
  const hex=(v:unknown)=>typeof v==="string"&&/^[ABCDEM][0-9]{4}$/.test(v);
  const fs=(v:unknown)=>Array.isArray(v)&&v.every(f=>features.includes(f))&&new Set(v).size===v.length;
  for(const c of m.cells){if(!keys(c,["id","sheet","terrain","settlement","coastal"])||!hex(c.id)||!c.id.startsWith(sheet)||c.sheet!==sheet||!Object.hasOwn(colors,c.terrain)||typeof c.coastal!=="boolean"||(c.settlement!==null&&typeof c.settlement!=="string")||ids.has(c.id))throw Error("Invalid map cell");ids.add(c.id);}
  const pairs=new Set<string>();
  for(const e of m.edges){if(!keys(e,["from","to","direction","features","higher_hex","seam"])||!ids.has(e.from)||!hex(e.to)||!Object.hasOwn(directions,e.direction)||!fs(e.features)||typeof e.seam!=="boolean"||(e.seam?e.to.startsWith(sheet):!ids.has(e.to))||(e.higher_hex!==null&&e.higher_hex!==e.from&&e.higher_hex!==e.to))throw Error("Invalid map edge");
    const pair=[e.from,e.to].sort().join(":");
    if(pairs.has(pair))throw Error("Duplicate edge");pairs.add(pair);
    if(e.seam){if(sheet==="M"||e.to.startsWith("M")||Math.abs(sheet.charCodeAt(0)-e.to.charCodeAt(0))!==1)throw Error("Invalid seam");}
    else {const [x,y]=center(e.from),[xx,yy]=center(e.to),[dx,dy]=directions[e.direction];if(Math.abs(xx-x-dx*D)>1e-6||Math.abs(yy-y-dy*D)>1e-6)throw Error("Invalid direction");}
  }
  for(const b of m.boundaries){if(!keys(b,["hex","direction","features","up"])||!ids.has(b.hex)||!Object.hasOwn(directions,b.direction)||!fs(b.features)||(b.up!==null&&!hex(b.up)))throw Error("Invalid boundary");}
  return m;
}

export function ownMapCounters(snapshot:HotseatSideViewSnapshot,sheet:string,cellIds:Set<string>):Map<string,string[]> {
  const result=new Map<string,string[]>();
  const prefix=snapshot.viewer_side==="axis"?"unit:it:":"unit:cw:";
  for(const u of snapshot.own.opening_toe??[]){
    if(u.unit_id.startsWith(prefix)&&u.recorded_location?.startsWith(sheet)&&cellIds.has(u.recorded_location)){
      const list=result.get(u.recorded_location)??[];list.push(u.unit_id);result.set(u.recorded_location,list);
    }
  }
  return result;
}

// Project the existing owner-only setup offer; this is not a new placement rule.
// The compiled command reducer remains authoritative at the saved revision.
export function freeMapPlacementOffers(snapshot:HotseatSideViewSnapshot){
  const side=snapshot.viewer_side;
  const pool=side==="axis"?snapshot.own.axis_free_placements:snapshot.own.cw_free_placements;
  const prefix=side==="axis"?"unit:it:":"unit:cw:";
  if(!pool)return {pending:[],cells:new Map<string,number>()};
  const ids=new Set(pool.requirements.map(r=>r.id));
  const pending=pool.requirements.filter(r=>r.unit_id.startsWith(prefix)&&snapshot.own.requirements.some(q=>q.id===r.id&&q.recorded_value===null));
  const occupancy=new Map<string,number>();
  for(const record of snapshot.own.requirements){
    if(ids.has(record.id)&&record.recorded_value!==null)occupancy.set(record.recorded_value,(occupancy.get(record.recorded_value)??0)+1);
  }
  const cells=new Map<string,number>();
  if(pending.length)for(const [cell,cap] of Object.entries(pool.cell_limits)){
    const remaining=cap-(occupancy.get(cell)??0);
    if(remaining>0)cells.set(cell,remaining);
  }
  return {pending,cells};
}

export type MapPlacementFocus={side:"axis"|"cw";requirement:string;unit:string;cell:string;digest:string};
export function confirmedMapPlacement(snapshot:HotseatSideViewSnapshot,requirement:string,cell:string):MapPlacementFocus|null{
  const side=snapshot.viewer_side;
  const pool=side==="axis"?snapshot.own.axis_free_placements:snapshot.own.cw_free_placements;
  const prefix=side==="axis"?"unit:it:":"unit:cw:";
  const offer=pool?.requirements.find(r=>r.id===requirement&&r.unit_id.startsWith(prefix));
  if(!offer||!pool||!Object.hasOwn(pool.cell_limits,cell)||!snapshot.own.requirements.some(r=>r.id===requirement&&r.recorded_value===cell)||!snapshot.own.opening_toe?.some(r=>r.unit_id===offer.unit_id&&r.requirement_id===requirement&&r.recorded_location===cell)||!("session_binding" in snapshot)||!snapshot.session_binding)return null;
  return {side,requirement,unit:offer.unit_id,cell,digest:snapshot.session_binding.snapshot_digest};
}
