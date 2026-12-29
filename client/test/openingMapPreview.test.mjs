import test from "node:test";
import assert from "node:assert/strict";
import {parseOpeningMapPreview} from "../src/opening-map-preview.ts";
const id="unit:cw:1-fr-mtr-marine";
const binding={snapshot_digest:"sha256:"+"a".repeat(64),store_version:19};
const snapshot={viewer_side:"cw",session_binding:binding,own:{opening_toe:[{unit_id:id,recorded_location:"C3926",requirement_id:"setup.cw.deployment.1.unit.0.location"}],opening_capabilities:[["10+",20,20,20,20,128]],opening_organisation:{dispositions:[[null,null,"independent",false]]}}};
const hex=id=>({id,sheet:id[0],terrain:"clear",settlement:null,coastal:true});
const stack=(hex,roots=[])=>({hex_id:hex,terrain_ceiling:6,sp_lower:0,sp_upper:0,unknown_roots:0,confirmed_counters:roots.length,counted_roots:roots.length,attached_counters:0,discretionary_counters:0,possible_tiny:roots.length,tiny_ceiling:5,tiny_status:"within-upper-bound",unattached_motorisation_points:0,road_space_limit:5,road_occupancy_known:false,status:"within-terrain-bound",forced_exception_ceiling:null,zoc_inputs:{combat_sp_lower:0,combat_sp_upper:0,raw_defence_lower:0,raw_defence_upper:roots.length?null:0,cohesion_known:false,qualification:"below-input-threshold",declaration_permitted:false},roots});
const root={unit_id:id,sp_lower:0,sp_upper:0,shell:false,quota:null,possible_tiny:true,reason:"zero-company-printed-marker-unverified"};
const supply=hex=>({hex_id:hex,regular:[],dummy_count:0,known_fuel:0,known_ammo:0,unknown_ammo_count:0,trace_verified:false,expenditure_permitted:false});
const tariff={fuel_per_land_charge:null,fuel_basis:"fuel-class-or-transport-unresolved",ammo_half_points_defend:1,ammo_half_points_nonphasing_barrage:2,ammo_half_points_phasing_assault:2,ammo_half_points_phasing_barrage:4,ammo_basis:"conditional-committed-counter",stage_spending_known:false,combat_commitment_known:false,expenditure_permitted:false};
const evidence=(charge,status)=>({charge,status,sufficient_candidates:[]});
const affordability={fuel:evidence(null,"charge-unresolved"),defend:evidence(1,"no-known-sufficient-direct-candidate"),nonphasing_barrage:evidence(1,"no-known-sufficient-direct-candidate"),phasing_assault:evidence(1,"no-known-sufficient-direct-candidate"),phasing_barrage:evidence(2,"no-known-sufficient-direct-candidate"),expenditure_permitted:false};
const noRoutes={status:"no-known-bidirectional-geometry-candidate",candidates:[]};
const supplyTrace={trace_mode:"medium-truck",budget_cp_quarters:40,odd_cpa_rounding_unresolved:false,direction_basis:"each-direction-independently-within-exact-half-cpa",normal:noRoutes,rainstorm:noRoutes,trace_verified:false,expenditure_permitted:false};
const preview={schema:"cna-opening-map-preview/v6",viewer_side:"cw",unit_id:id,origin:hex("C3926"),mode:"motorised",movement_allowance:20,route_mode:"motorised",origin_stack:stack("C3926",[root]),origin_supply:supply("C3926"),supply_tariff:tariff,origin_affordability:affordability,supply_trace:supplyTrace,holding_box_counters:0,capability_flags:128,neighbors:[{destination:hex("C3925"),direction:"W",features:[],higher_hex:null,elevation:"none",seam:false,base_terrain_cp:2,cost_status:"terrain-only",own_stack:stack("C3925"),own_supply:supply("C3925"),zoc_edge_status:"entry-eligibility-unresolved",route_options:[{route:"off-route",normal:{status:"hypothetical",cp_quarters:8,reason:"terrain-and-edge-only"},rainstorm:{status:"hypothetical",cp_quarters:8,reason:"terrain-and-edge-only"}}]}],execution_permitted:false,session_binding:binding};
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
    {...preview,supply_trace:{...supplyTrace,trace_verified:true}},
    {...preview,supply_trace:{...supplyTrace,budget_cp_quarters:41}},

    {...preview,origin_supply:{...preview.origin_supply,known_fuel:10}},
    {...preview,origin_supply:{...preview.origin_supply,regular:[{inventory_id:"opponent",fuel_points:10,ammo_points:10}]}},
    {...preview,supply_tariff:{...preview.supply_tariff,expenditure_permitted:true}},
    {...preview,origin_affordability:{...affordability,defend:{charge:1,status:"confirmed-individually-sufficient-candidate",sufficient_candidates:["fake"]}}},

    {...preview,supply_tariff:{...preview.supply_tariff,ammo_half_points_phasing_assault:3}},
    {...preview,origin_stack:{...preview.origin_stack,zoc_inputs:{...preview.origin_stack.zoc_inputs,declaration_permitted:true}}},
    {...preview,origin_stack:{...preview.origin_stack,zoc_inputs:{...preview.origin_stack.zoc_inputs,qualification:"cohesion-and-availability-unresolved"}}},
    {...preview,neighbors:[{...preview.neighbors[0],zoc_edge_status:"source-edge-blocked"}]},
    {...preview,neighbors:[...preview.neighbors,...preview.neighbors]},
    {...preview,neighbors:[{...preview.neighbors[0],features:["road"]}]},
    {...preview,neighbors:[{...preview.neighbors[0],higher_hex:"C3925",elevation:"down"}]},
  ])assert.throws(()=>parseOpeningMapPreview(altered,snapshot,id));
  assert.throws(()=>parseOpeningMapPreview(preview,{...snapshot,own:{...snapshot.own,opening_capabilities:[["10+",20,20,20,20,132]]}},id));
});

test("routed own supply evidence has independent positive bounded paths and exact real stock",()=>{
  const real={inventory_id:"own-test",kind:"regular-supply-unit",location:"C3925",fuel_points:10,ammo_points:5};
  const own={...snapshot,own:{...snapshot.own,initial_supplies:[real],opening_logistics:{regular_supply_count:1}}};
  const stock={...supply("C3925"),regular:[{inventory_id:real.inventory_id,fuel_points:10,ammo_points:5}],known_fuel:10,known_ammo:5};
  const step={from:"C3926",to:"C3925",direction:"W",features:[],seam:false,route:"off-route",cp_quarters:8};
  const paid=n=>({charge:n,status:"confirmed-individually-sufficient-candidate",sufficient_candidates:[real.inventory_id]});
  const routedAffordability={fuel:evidence(null,"charge-unresolved"),defend:paid(1),nonphasing_barrage:paid(1),phasing_assault:paid(1),phasing_barrage:paid(2),expenditure_permitted:false};
  const candidate={stock,affordability:routedAffordability,unit_to_dump:{cp_quarters:8,steps:[step]},dump_to_unit:{cp_quarters:8,steps:[{...step,from:step.to,to:step.from,direction:"E"}]}};
  const normal={status:"conditional-geometry-candidates",candidates:[candidate]};
  const good={...preview,neighbors:[{...preview.neighbors[0],own_supply:stock}],supply_trace:{...supplyTrace,normal}};
  assert.deepEqual(parseOpeningMapPreview(good,own,id),good);
  for(const bad of [
    {...candidate,stock:{...stock,regular:[{...stock.regular[0],inventory_id:"foreign"}]}},
    {...candidate,affordability:{...routedAffordability,defend:{...paid(1),sufficient_candidates:["foreign"]}}},

    {...candidate,unit_to_dump:{cp_quarters:9,steps:[step]}},
    {...candidate,unit_to_dump:{cp_quarters:8,steps:[{...step,direction:"E"}]}},
    {...candidate,unit_to_dump:{cp_quarters:8,steps:[{...step,route:"railroad"}]}},
    {...candidate,dump_to_unit:{cp_quarters:41,steps:[{...step,from:step.to,to:step.from,direction:"E",cp_quarters:41}]}},
  ])assert.throws(()=>parseOpeningMapPreview({...good,supply_trace:{...good.supply_trace,normal:{...normal,candidates:[bad]}}},own,id));
});
