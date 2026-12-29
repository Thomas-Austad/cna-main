import test from "node:test";
import assert from "node:assert/strict";
import {parseOpeningMapPreview} from "../src/opening-map-preview.ts";
const id="unit:cw:1-fr-mtr-marine";
const binding={snapshot_digest:"sha256:"+"a".repeat(64),store_version:19};
const snapshot={viewer_side:"cw",session_binding:binding,own:{opening_toe:[{unit_id:id,recorded_location:"C3926",requirement_id:"setup.cw.deployment.1.unit.0.location"}],opening_capabilities:[["10+",20,20,20,20,128]],opening_organisation:{dispositions:[[null,null,"independent",false]]}}};
const hex=id=>({id,sheet:id[0],terrain:"clear",settlement:null,coastal:true});
const stack=(hex,roots=[])=>({hex_id:hex,terrain_ceiling:6,sp_lower:0,sp_upper:0,unknown_roots:0,confirmed_counters:roots.length,counted_roots:roots.length,attached_counters:0,discretionary_counters:0,possible_tiny:roots.length,tiny_ceiling:5,tiny_status:"within-upper-bound",unattached_motorisation_points:0,road_space_limit:5,road_occupancy_known:false,status:"within-terrain-bound",forced_exception_ceiling:null,zoc_inputs:{combat_sp_lower:0,combat_sp_upper:0,raw_defence_lower:0,raw_defence_upper:roots.length?null:0,cohesion_known:false,qualification:"below-input-threshold",declaration_permitted:false},roots});
const root={unit_id:id,sp_lower:0,sp_upper:0,shell:false,quota:null,possible_tiny:true,reason:"zero-company-printed-marker-unverified"};
const preview={schema:"cna-opening-map-preview/v4",viewer_side:"cw",unit_id:id,origin:hex("C3926"),mode:"motorised",movement_allowance:20,route_mode:"motorised",origin_stack:stack("C3926",[root]),holding_box_counters:0,capability_flags:128,neighbors:[{destination:hex("C3925"),direction:"W",features:[],higher_hex:null,elevation:"none",seam:false,base_terrain_cp:2,cost_status:"terrain-only",own_stack:stack("C3925"),zoc_edge_status:"entry-eligibility-unresolved",route_options:[{route:"off-route",normal:{status:"hypothetical",cp_quarters:8,reason:"terrain-and-edge-only"},rainstorm:{status:"hypothetical",cp_quarters:8,reason:"terrain-and-edge-only"}}]}],execution_permitted:false,session_binding:binding};
test("nearby response is bound to selected owner, unit, saved location and actual capability",()=>{
  assert.deepEqual(parseOpeningMapPreview(preview,snapshot,id),preview);
  for(const altered of [
    {...preview,viewer_side:"axis"},
    {...preview,unit_id:"unit:cw:fake"},
    {...preview,origin:hex("C3927")},
    {...preview,session_binding:{...binding,store_version:18}},
    {...preview,execution_permitted:true},
    {...preview,movement_allowance:30},
    {...preview,origin_stack:{...preview.origin_stack,sp_upper:99}},
    {...preview,origin_stack:{...preview.origin_stack,roots:[{...root,unit_id:"unit:it:fake"}]}},
    {...preview,origin_stack:{...preview.origin_stack,forced_exception_ceiling:8}},
    {...preview,neighbors:[{...preview.neighbors[0],route_options:[{route:"off-route",normal:{status:"hypothetical",cp_quarters:0,reason:"terrain-and-edge-only"},rainstorm:{status:"prohibited",cp_quarters:null,reason:"terrain-cost-unresolved"}}]}]},
    {...preview,opponent:{units:[]}},
    {...preview,origin_stack:{...preview.origin_stack,zoc_inputs:{...preview.origin_stack.zoc_inputs,declaration_permitted:true}}},
    {...preview,origin_stack:{...preview.origin_stack,zoc_inputs:{...preview.origin_stack.zoc_inputs,qualification:"cohesion-and-availability-unresolved"}}},
    {...preview,neighbors:[{...preview.neighbors[0],zoc_edge_status:"source-edge-blocked"}]},
    {...preview,neighbors:[...preview.neighbors,...preview.neighbors]},
    {...preview,neighbors:[{...preview.neighbors[0],features:["road"]}]},
    {...preview,neighbors:[{...preview.neighbors[0],higher_hex:"C3925",elevation:"down"}]},
  ])assert.throws(()=>parseOpeningMapPreview(altered,snapshot,id));
  assert.throws(()=>parseOpeningMapPreview(preview,{...snapshot,own:{...snapshot.own,opening_capabilities:[["10+",20,20,20,20,132]]}},id));
});
