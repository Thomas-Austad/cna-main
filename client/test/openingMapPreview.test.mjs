import test from "node:test";
import assert from "node:assert/strict";
import {parseOpeningMapPreview} from "../src/opening-map-preview.ts";
const id="unit:cw:1-fr-mtr-marine";
const binding={snapshot_digest:"sha256:"+"a".repeat(64),store_version:19};
const snapshot={viewer_side:"cw",session_binding:binding,own:{opening_toe:[{unit_id:id,recorded_location:"C3926"}],opening_capabilities:[["10+",20,20,20,20,128]]}};
const hex=id=>({id,sheet:id[0],terrain:"clear",settlement:null,coastal:true});
const preview={schema:"cna-opening-map-preview/v2",viewer_side:"cw",unit_id:id,origin:hex("C3926"),mode:"motorised",movement_allowance:20,route_mode:"motorised",capability_flags:128,neighbors:[{destination:hex("C3925"),direction:"W",features:[],higher_hex:null,elevation:"none",seam:false,base_terrain_cp:2,cost_status:"terrain-only",route_options:[{route:"off-route",normal:{status:"hypothetical",cp_quarters:8,reason:"terrain-and-edge-only"},rainstorm:{status:"hypothetical",cp_quarters:8,reason:"terrain-and-edge-only"}}]}],execution_permitted:false,session_binding:binding};
test("nearby response is bound to selected owner, unit, saved location and actual capability",()=>{
  assert.deepEqual(parseOpeningMapPreview(preview,snapshot,id),preview);
  for(const altered of [
    {...preview,viewer_side:"axis"},
    {...preview,unit_id:"unit:cw:fake"},
    {...preview,origin:hex("C3927")},
    {...preview,session_binding:{...binding,store_version:18}},
    {...preview,execution_permitted:true},
    {...preview,movement_allowance:30},
    {...preview,neighbors:[{...preview.neighbors[0],route_options:[{route:"off-route",normal:{status:"hypothetical",cp_quarters:0,reason:"terrain-and-edge-only"},rainstorm:{status:"prohibited",cp_quarters:null,reason:"terrain-cost-unresolved"}}]}]},
    {...preview,opponent:{units:[]}},
    {...preview,neighbors:[...preview.neighbors,...preview.neighbors]},
    {...preview,neighbors:[{...preview.neighbors[0],features:["road"]}]},
    {...preview,neighbors:[{...preview.neighbors[0],higher_hex:"C3925",elevation:"down"}]},
  ])assert.throws(()=>parseOpeningMapPreview(altered,snapshot,id));
  assert.throws(()=>parseOpeningMapPreview(preview,{...snapshot,own:{...snapshot.own,opening_capabilities:[["10+",20,20,20,20,132]]}},id));
});
