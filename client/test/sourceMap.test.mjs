import test from "node:test";
import assert from "node:assert/strict";
import {parseMap,center,D,ownMapCounters} from "../src/source-map-parser.ts";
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
