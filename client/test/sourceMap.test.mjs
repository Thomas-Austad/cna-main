import test from "node:test";
import assert from "node:assert/strict";
import {parseMap,center,D,ownMapCounters,freeMapPlacementOffers,confirmedMapPlacement} from "../src/source-map-parser.ts";
test("sheet preview bound to current owner and exact session, no extraneous private fields",()=>{
  const binding={store_version:19,snapshot_digest:"sha256:test"};
  const snapshot={viewer_side:"cw",session_binding:binding};
  const raw={schema:"cna-source-map-sheet/v1",sheet:"C",odd_rows_shift:"west",viewer_side:"cw",session_binding:binding,execution_permitted:false,cells:[{id:"C3926",sheet:"C",terrain:"clear",settlement:null,coastal:false}],edges:[],boundaries:[]};
  assert.equal(parseMap(raw,snapshot,"C"),raw);
  const next={...raw.cells[0],id:"C3925"};
  const edge={from:"C3926",to:"C3925",direction:"W",features:["track"],higher_hex:null,seam:false};
  const two={...raw,cells:[...raw.cells,next],edges:[edge]};
  assert.equal(parseMap(two,snapshot,"C"),two);
  assert.throws(()=>parseMap({...two,edges:[{...edge,direction:"E"}]},snapshot,"C"));
  assert.throws(()=>parseMap({...two,edges:[{...edge,to:"M0500",seam:true}]},snapshot,"C"));
  assert.throws(()=>parseMap({...two,edges:[edge,edge]},snapshot,"C"));

  for(const bad of [{...raw,viewer_side:"axis"},{...raw,session_binding:{...binding,store_version:18}},{...raw,opponent_units:[]},{...raw,cells:[...raw.cells,...raw.cells]},{...raw,execution_permitted:true},{...raw,cells:[{...raw.cells[0],id:"D3926"}]}])assert.throws(()=>parseMap(bad,snapshot,"C"));
});
test("northward rows and west-shifted odd rows form pointy-top centers",()=>{
  const a=center("C3926"),b=center("C4026"),c=center("C3925");
  assert.ok(b[1]<a[1]);assert.ok(Math.abs(b[0]-a[0]-D/2)<1e-9);assert.ok(c[0]<a[0]);
});

test("overlay accepts only matching owner and saved source-map location",()=>{
 const sample={viewer_side:"cw",own:{opening_toe:[{unit_id:"unit:cw:ok",recorded_location:"C3926"},{unit_id:"unit:it:foreign",recorded_location:"C3926"},{unit_id:"unit:cw:pending",recorded_location:null},{unit_id:"unit:cw:off",recorded_location:"C9999"}]}};
 assert.deepEqual([...ownMapCounters(sample,"C",new Set(["C3926"]))],[["C3926",["unit:cw:ok"]]]);
});

test("map placement only projects pending own offers with remaining shared capacity",()=>{
 const axisPool={requirements:[{id:"a",unit_id:"unit:it:placed"},{id:"b",unit_id:"unit:it:pending"},{id:"foreign",unit_id:"unit:cw:foreign"}],cell_limits:{A0101:1,A0102:2}};
 const snapshot={viewer_side:"axis",own:{axis_free_placements:axisPool,cw_free_placements:{requirements:[{id:"c",unit_id:"unit:cw:hidden"}],cell_limits:{D0101:6}},requirements:[{id:"a",recorded_value:"A0101"},{id:"b",recorded_value:null},{id:"foreign",recorded_value:null},{id:"not-pool",recorded_value:"A0102"}]}};
 const offers=freeMapPlacementOffers(snapshot);
 assert.deepEqual(offers.pending.map(p=>p.id),["b"]);
 assert.deepEqual([...offers.cells],[["A0102",2]]);
 const completed={...snapshot,own:{...snapshot.own,requirements:[{id:"a",recorded_value:"A0101"},{id:"b",recorded_value:"A0102"}]}};
 assert.equal(freeMapPlacementOffers(completed).cells.size,0);
});

test("map success focus requires exact current owner, saved requirement and registry cell",()=>{
 const pool={requirements:[{id:"b",unit_id:"unit:cw:pending"}],cell_limits:{D0101:6,D0102:6}};
 const snap={viewer_side:"cw",session_binding:{snapshot_digest:"sha256:next"},own:{cw_free_placements:pool,requirements:[{id:"b",recorded_value:"D0101"}],opening_toe:[{unit_id:"unit:cw:pending",requirement_id:"b",recorded_location:"D0101"}]}};
 assert.deepEqual(confirmedMapPlacement(snap,"b","D0101"),{side:"cw",requirement:"b",unit:"unit:cw:pending",cell:"D0101",digest:"sha256:next"});
 assert.equal(confirmedMapPlacement(snap,"b","D0102"),null);
 assert.equal(confirmedMapPlacement({...snap,viewer_side:"axis"},"b","D0101"),null);
 assert.equal(confirmedMapPlacement({...snap,own:{...snap.own,opening_toe:[]}},"b","D0101"),null);
});
