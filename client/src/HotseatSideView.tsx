import {confirmedMapPlacement,type MapPlacementFocus} from "./source-map-parser";
import {SourceMap} from "./SourceMap";
import {HexMap} from "./HexMap";
import {parseOpeningMapPreview,type OpeningMapPreview,type StackReport,type DirectSupply,type SupplyTariff,type DirectAffordability,type SupplyTrace} from "./opening-map-preview";
import { useRef, useState, type ChangeEvent, type Dispatch, type SetStateAction } from "react";
import {
  MAX_HOTSEAT_VIEW_BYTES,
  createHotseatReadGate,
  parseHotseatSideView,
  prepareConditionalOpeningReserveCommand,
  prepareFirstLineTruckBatchCommand,
  prepareFirstLineTruckCommand,
  prepareAxisFreePlacementCommand,
  prepareSaharanOpeningPlacementCommand,
  prepareCairoOpeningPlacementCommand,
  prepareAlexandriaOpeningPlacementCommand,
  prepareSupplementalFixedRosterCommand,
  prepareOpeningMotorisationCommand,
  prepareMotorisationDistributionCommand,
  prepareUnattachedMotorisationCommand,
  prepareOpeningCompletionCommand,
  prepareOpeningFleetCommand,
  prepareOpeningOrganisationCommand,
  prepareFixedOpeningGroupCommand,
  prepareFixedOpeningUnitCommand,
  prepareOpeningDummySupplyGroupCommand,
  preparePlayerSupplyGroupCommand,
  recordedFixedGroupExcerpts,
  type HotseatSide,
  type HotseatSideView as HotseatSideViewSnapshot,
} from "./hotseat-side-view-parser.js";

type PreparedHotseatCommand =
  | ReturnType<typeof prepareAxisFreePlacementCommand>
  | ReturnType<typeof prepareSaharanOpeningPlacementCommand>
  | ReturnType<typeof prepareCairoOpeningPlacementCommand>
  | ReturnType<typeof prepareAlexandriaOpeningPlacementCommand>
  | ReturnType<typeof prepareSupplementalFixedRosterCommand>
  | ReturnType<typeof prepareOpeningMotorisationCommand>
  | ReturnType<typeof prepareMotorisationDistributionCommand>
  | ReturnType<typeof prepareUnattachedMotorisationCommand>
  | ReturnType<typeof prepareOpeningCompletionCommand>
  | ReturnType<typeof prepareOpeningOrganisationCommand>
  | ReturnType<typeof prepareFirstLineTruckCommand>
  | ReturnType<typeof prepareFixedOpeningGroupCommand>
  | ReturnType<typeof prepareFixedOpeningUnitCommand>
  | ReturnType<typeof prepareFirstLineTruckBatchCommand>
  | ReturnType<typeof preparePlayerSupplyGroupCommand>
  | ReturnType<typeof prepareOpeningDummySupplyGroupCommand>
  | ReturnType<typeof prepareConditionalOpeningReserveCommand>;

declare global {
  interface Window {
    __CNA_LOCAL_HOTSEAT__?: { nonce: string };
  }
}

function printedCell(cell: { kind: "numeric" | "printed" | "blank"; value?: number | string }) {
  return cell.kind === "blank" ? "—" : String(cell.value);
}

function OwnSupply({stock,label}:{stock:DirectSupply;label:string}){
 return <section aria-label={label}><h5>{label}</h5><p>{stock.regular.length} confirmed real supply counters; {stock.known_fuel} known fuel, {stock.known_ammo} known ammunition, {stock.unknown_ammo_count} unknown ammunition counters; {stock.dummy_count} dummies (never payable).</p><ul>{stock.regular.map(r=><li key={r.inventory_id}>{r.inventory_id}: fuel {r.fuel_points}; ammo {r.ammo_points??"unknown, not spendable"}</li>)}</ul><p>Same-hex candidates only. No traced supply or expenditure authorization.</p></section>
}
function SupplyCost({tariff,affordability}:{tariff:SupplyTariff;affordability:DirectAffordability}){
 const ammo=(n:number|null)=>n===null?"unresolved":String(n/2);
 return <section aria-label="Abstract supply tariff"><h5>Selected counter · abstract supply tariff</h5><p>Fuel per charge: {tariff.fuel_per_land_charge??"unresolved"} ({tariff.fuel_basis}). First land movement per stage and again when CPA is exceeded; rail/sea no charge. Actual stage spending unknown.</p><p>Ammo if committed: defend {ammo(tariff.ammo_half_points_defend)}, nonphasing barrage {ammo(tariff.ammo_half_points_nonphasing_barrage)}, phasing assault {ammo(tariff.ammo_half_points_phasing_assault)}, phasing barrage {ammo(tariff.ammo_half_points_phasing_barrage)}. {tariff.ammo_basis}. Company halves round up together per side/combat; actual commitment, supply trace and payment unresolved.</p><h6>Direct same-hex single-counter affordability</h6><ul>{([["Fuel",affordability.fuel],["Defend",affordability.defend],["Nonphasing barrage",affordability.nonphasing_barrage],["Phasing assault",affordability.phasing_assault],["Phasing barrage",affordability.phasing_barrage]] as const).map(([label,entry])=><li key={label}>{label}: {entry.charge??"unresolved"} · {entry.status} {entry.sufficient_candidates.length? " · "+entry.sufficient_candidates.join(", "):""}</li>)}</ul><p>Each candidate alone covers the selected counter's isolated charge; no group rounding or pooled payment is assumed. No known candidate here is not a global shortage.</p><p>No fuel prevents fuel-costing land movement; no ammo prevents the owed combat. Only ammo-owing defenders count for supply surrender (R-129). No action is executing.</p></section>
}
function SupplyRange({trace}:{trace:SupplyTrace}){
 return <section aria-label="Conditional supply range"><h5>Conditional supply range · SPI 32.16</h5><p>Trace mode: {trace.trace_mode}; each direction budget {trace.budget_cp_quarters===null?"unresolved":trace.budget_cp_quarters/4+" CP"}. {trace.odd_cpa_rounding_unresolved?"Exact half used conservatively; printed odd-CPA rounding example unresolved. ":""}Both directions separately must fit; not a combined round-trip charge. No rail riding, enemy information or legal traced supply guarantee.</p>{([["Normal weather",trace.normal],["Rainstorm",trace.rainstorm]] as const).map(([w,r])=><details key={w} open={w==="Normal weather"}><summary>{w} · {r.status} · {r.candidates.length} off-origin stock hexes</summary>{r.candidates.map(c=><section key={c.stock.hex_id}><h6>{c.stock.hex_id} · {c.stock.regular.length} real stock counters</h6><p>Known fuel {c.stock.known_fuel}; known ammo {c.stock.known_ammo}; unknown ammo counters {c.stock.unknown_ammo_count}. No dummies payable.</p><p>Unit→dump {c.unit_to_dump.cp_quarters/4} CP; dump→unit {c.dump_to_unit.cp_quarters/4} CP.</p><details><summary>Isolated affordability at this conditional endpoint</summary><ul>{c.stock.regular.map(r=><li key={r.inventory_id}>{r.inventory_id}: fuel {r.fuel_points}; ammo {r.ammo_points??"unknown"}</li>)}</ul><ul>{([["Fuel",c.affordability.fuel],["Defend",c.affordability.defend],["Nonphasing barrage",c.affordability.nonphasing_barrage],["Phasing assault",c.affordability.phasing_assault],["Phasing barrage",c.affordability.phasing_barrage]] as const).map(([label,a])=><li key={label}>{label}: {a.charge??"unresolved"} · {a.status}{a.sufficient_candidates.length?" · "+a.sufficient_candidates.join(", "):""}</li>)}</ul><p>Only individual real-stock sufficiency; no traced payment, pooling, or group rounding.</p></details>{([["Unit to dump",c.unit_to_dump],["Dump to unit",c.dump_to_unit]] as const).map(([label,p])=><details key={label}><summary>{label} · {p.steps.length} crossings</summary><ol>{p.steps.map((s,i)=><li key={i}>{s.from} → {s.to} · {s.route} · {s.cp_quarters/4} CP</li>)}</ol></details>)}</section>)}</details>)}<p>Only known conditional geometry paths are shown. Missing candidate is not a global supply shortage. Same-hex stock is shown separately; no trace or charge is verified.</p></section>
}
function OwnStack({stack,label}:{stack:StackReport;label:string}){
  return <section aria-label={label}><h5>{label}</h5><p>Own stacking points {stack.sp_lower===stack.sp_upper?stack.sp_lower:stack.sp_lower+"–"+stack.sp_upper} / {stack.terrain_ceiling??"no land ceiling"}; {stack.status}. {stack.confirmed_counters} confirmed counters, {stack.counted_roots} independent roots, {stack.attached_counters} attached counters counted through their parents.</p>
    <p>{stack.discretionary_counters} discretionary counters; {stack.unknown_roots} SP bounds unresolved. Possible tiny-company markers {stack.possible_tiny} / {stack.tiny_ceiling??"no city limit"} ({stack.tiny_status}).</p>
    <p>{stack.unattached_motorisation_points} unattached motorisation points; actual road-space occupancy unknown (road limit {stack.road_space_limit} SP). No opponent units or movement legality inferred.</p>
    <section aria-label="Own ZOC qualification inputs"><h4>Own ZOC qualification inputs</h4><p>Combat stacking SP {stack.zoc_inputs.combat_sp_lower}–{stack.zoc_inputs.combat_sp_upper} (strictly greater than 1 required); raw defensive close-assault input {stack.zoc_inputs.raw_defence_lower}–{stack.zoc_inputs.raw_defence_upper??"unknown"} (at least 10 required).</p><p>{stack.zoc_inputs.qualification} · cohesion and actual availability not established. No actual control declared. Non-phasing declaration is only at actual movement segment start or arrival, never here.</p></section>
    <details><summary>Own stack contributions</summary><ul>{stack.roots.map(r=><li key={r.unit_id}>{r.unit_id}: {r.sp_lower===r.sp_upper?r.sp_lower:r.sp_lower+"–"+r.sp_upper} SP ({r.reason}){r.quota?"; shell slots "+r.quota.matched_lower+"–"+r.quota.matched_upper+" / "+r.quota.slots:""}</li>)}</ul></details>
  </section>;
}

export function HotseatSideView() {
  const [fleetChoice,setFleetChoice]=useState("");
  const [requestedSide, setRequestedSide] = useState<HotseatSide | "">("");
  const [liveMap,setLiveMap]=useState(false);
  const [mapFocus,setMapFocus]=useState<MapPlacementFocus|null>(null);
  const capabilityDetails = useRef<HTMLDetailsElement>(null);
  const [snapshot, setSnapshot] = useState<HotseatSideViewSnapshot | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [freeUnit,setFreeUnit]=useState("");
  const [capabilityUnit,setCapabilityUnit]=useState("");
  const [nearby,setNearby]=useState<OpeningMapPreview|null>(null);
  const [nearbyTarget,setNearbyTarget]=useState("");
  const [nearbyError,setNearbyError]=useState("");
  const [nearbyBusy,setNearbyBusy]=useState(false);
  const nearbyTicket=useRef(0);
  const [capabilityMotion,setCapabilityMotion]=useState("movement");
  const [capabilitySpend,setCapabilitySpend]=useState("0");
  const [freeCell,setFreeCell]=useState("");
  const [saharanCell,setSaharanCell]=useState("");
  const [cairoCells,setCairoCells]=useState<Record<string,string>>({});
  const [alexandriaCells,setAlexandriaCells]=useState<Record<string,string>>({});
  const [unattachedInputs,setUnattachedInputs]=useState<Record<string,string>>({});
  const [distributionInputs,setDistributionInputs]=useState<Record<string,string>>({});
  const [selectedSplits, setSelectedSplits] = useState<Record<string, string>>({});
  const [selectedSupplyLocations, setSelectedSupplyLocations] = useState<Record<string, string>>({});
  const [preparedCommand, setPreparedCommand] = useState<string | null>(null);
  const [preparedSupplyCommand, setPreparedSupplyCommand] = useState<string | null>(null);
  const [preparedReserveCommand, setPreparedReserveCommand] = useState<string | null>(null);
  const [selectedDummyLocations, setSelectedDummyLocations] = useState<Record<string, string>>({});
  const [preparedDummyCommand, setPreparedDummyCommand] = useState<string | null>(null);
  const [preparedFixedGroup, setPreparedFixedGroup] = useState<string | null>(null);
  const [preparedFixedUnit, setPreparedFixedUnit] = useState<string | null>(null);
  const [needsRefresh, setNeedsRefresh] = useState(false);
  const [bridgeBusy, setBridgeBusy] = useState(false);
  const readGate = useRef(createHotseatReadGate());
  const bridgeNonce = window.__CNA_LOCAL_HOTSEAT__?.nonce ?? null;

  function selectSide(event: ChangeEvent<HTMLSelectElement>) {
    const nextSide = event.currentTarget.value as HotseatSide | "";
    readGate.current.selectSide(nextSide);
    setMapFocus(null);setLiveMap(false);setSnapshot(null);
    nearbyTicket.current++;setNearby(null);setNearbyBusy(false);setNearbyError("");setNearbyTarget("");
    setError(null);
    setFreeUnit(""); setFreeCell(""); setSaharanCell(""); setCairoCells({}); setAlexandriaCells({});
    setSelectedSplits({});
    setPreparedCommand(null);
    setSelectedSupplyLocations({});
    setPreparedSupplyCommand(null);
    setPreparedReserveCommand(null);
    setSelectedDummyLocations({});
    setPreparedDummyCommand(null);
    setPreparedFixedGroup(null);
    setPreparedFixedUnit(null);
    setNeedsRefresh(false);
    setBridgeBusy(false);
    setRequestedSide(nextSide);
  }

  async function loadNearby(unit:string){
    if(!bridgeNonce||!snapshot||!("session_binding" in snapshot)||!snapshot.session_binding)return;
    const ticket=++nearbyTicket.current;
    setNearby(null);setNearbyTarget("");setNearbyError("");setNearbyBusy(true);
    try{
      const response=await fetch("/api/nearby",{method:"POST",headers:{"Content-Type":"application/json","X-CNA-Session":bridgeNonce},body:JSON.stringify({side:snapshot.viewer_side,unit,session:snapshot.session_binding,target:null})});
      const result=await response.json();
      if(!response.ok||!result.preview)throw new Error(result.error??"Nearby map preview unavailable");
      const parsed=parseOpeningMapPreview(result.preview,snapshot,unit);
      if(nearbyTicket.current===ticket)setNearby(parsed);
    }catch(cause){if(nearbyTicket.current===ticket)setNearbyError(cause instanceof Error?cause.message:"Nearby map preview failed");}
    finally{if(nearbyTicket.current===ticket)setNearbyBusy(false);}
  }

  async function loadLiveView(side: HotseatSide | "") {
    if (!bridgeNonce || !side) return;
    const ticket = readGate.current.beginRead(side);
    setMapFocus(null);setLiveMap(false);setSnapshot(null);
    setError(null);
    setSelectedSplits({});
    setSelectedSupplyLocations({});
    setSelectedDummyLocations({});
    setPreparedCommand(null);
    setPreparedSupplyCommand(null);
    setPreparedReserveCommand(null);
    setPreparedDummyCommand(null);
    setPreparedFixedGroup(null);
    setPreparedFixedUnit(null);
    setNeedsRefresh(false);
    try {
      const response = await fetch("/api/view", {
        method: "POST",
        headers: { "Content-Type": "application/json", "X-CNA-Session": bridgeNonce },
        body: JSON.stringify({ side }),
      });
      const result = await response.json() as { view?: unknown; error?: string };
      if (!response.ok || !result.view) throw new Error(result.error ?? "The compiled local session did not return a view.");
      const parsed = parseHotseatSideView(result.view, side);
      if (readGate.current.isCurrent(ticket)){setSnapshot(parsed);setLiveMap(true);}
    } catch (cause) {
      if (readGate.current.isCurrent(ticket)) setError(cause instanceof Error ? cause.message : "The compiled local view could not be loaded.");
    }
  }

  async function deliverCommand(
    command: PreparedHotseatCommand,
    setPrepared: Dispatch<SetStateAction<string | null>>,
    marker: string,
    mapPlacement?:{requirement:string;cell:string},
  ) {
    if (!bridgeNonce) {
      const blob = new Blob([`${JSON.stringify(command, null, 2)}\n`], { type: "application/json" });
      const objectUrl = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = objectUrl;
      link.download = "cna-hotseat-command.json";
      link.click();
      window.setTimeout(() => URL.revokeObjectURL(objectUrl), 1000);
      setPrepared(marker);
      setError(null);
      return;
    }
    const side = requestedSide;
    if (!side) {
      setError("Choose a side before recording a local command.");
      return;
    }
    const ticket = readGate.current.beginRead(side);
    setMapFocus(null);setLiveMap(false);setSnapshot(null);
    setError(null);
    setBridgeBusy(true);
    setPrepared("applying");
    try {
      const response = await fetch("/api/apply", {
        method: "POST",
        headers: { "Content-Type": "application/json", "X-CNA-Session": bridgeNonce },
        body: JSON.stringify({ side, command }),
      });
      const result = await response.json() as { outcome?: string; view?: unknown; error?: string };
      if (result.outcome === "committed-needs-refresh" || result.outcome === "unknown") {
        if (readGate.current.isCurrent(ticket)) {
          setMapFocus(null);setLiveMap(false);setSnapshot(null);
          setPrepared("needs-refresh");
          setNeedsRefresh(true);
          setError(result.error ?? "The outcome is uncertain. Reload the live view; do not repeat this command.");
        }
        return;
      }
      if (result.outcome === "rejected") {
        if (readGate.current.isCurrent(ticket) && result.view) {
          setSnapshot(parseHotseatSideView(result.view, side));setLiveMap(true);
          setPrepared(null);
          setError(result.error ?? "The compiled runtime rejected the command.");
        } else {
          throw new Error(result.error ?? "The compiled runtime rejected the command.");
        }
        return;
      }
      if (!response.ok || result.outcome !== "recorded" || !result.view) {
        throw new Error(result.error ?? "The compiled runtime did not confirm the command.");
      }
      const parsed = parseHotseatSideView(result.view, side);
      if (command.schema === "cna-local-hotseat-command/v4" || command.schema === "cna-local-hotseat-command/v5" || command.schema === "cna-local-hotseat-command/v6") {
        const requirement = parsed.own.requirements.find((item) => item.id === command.requirement_id);
        const exactRecord = requirement?.recorded_value === command.location;
        const exactGroup = command.operation === "fixed-opening-group-confirmation" &&
          parsed.own.fixed_groups.some((group) => group.id === command.requirement_id && group.location === command.location &&
            (command.schema !== "cna-local-hotseat-command/v6" || group.location_kind === command.location_kind) &&
            group.unit_ids.length === command.unit_ids.length && group.unit_ids.every((unitId, index) => unitId === command.unit_ids[index]));
        const exactUnit = command.operation === "fixed-opening-unit-confirmation" &&
          (command.schema === "cna-local-hotseat-command/v5"
            ? (parsed.schema === "cna-local-hotseat-view/v15" || (parsed.schema === "cna-local-hotseat-view/v16" || (parsed.schema === "cna-local-hotseat-view/v17" || (parsed.schema === "cna-local-hotseat-view/v18" || (parsed.schema === "cna-local-hotseat-view/v19" || (parsed.schema === "cna-local-hotseat-view/v20" || (parsed.schema === "cna-local-hotseat-view/v21" || (parsed.schema === "cna-local-hotseat-view/v22" || (parsed.schema === "cna-local-hotseat-view/v23" || (parsed.schema === "cna-local-hotseat-view/v24" || (parsed.schema === "cna-local-hotseat-view/v25" || (parsed.schema === "cna-local-hotseat-view/v26" || (parsed.schema === "cna-local-hotseat-view/v27" || (parsed.schema === "cna-local-hotseat-view/v28" || (parsed.schema === "cna-local-hotseat-view/v29" || (parsed.schema === "cna-local-hotseat-view/v30" || (parsed.schema === "cna-local-hotseat-view/v31" || (parsed.schema === "cna-local-hotseat-view/v32" || (parsed.schema === "cna-local-hotseat-view/v33" || (parsed.schema === "cna-local-hotseat-view/v34" || (parsed.schema === "cna-local-hotseat-view/v35" || (parsed.schema === "cna-local-hotseat-view/v36" || (parsed.schema === "cna-local-hotseat-view/v37" || (parsed.schema === "cna-local-hotseat-view/v38" || (parsed.schema === "cna-local-hotseat-view/v39" || parsed.schema === "cna-local-hotseat-view/v40")))))))))))))))))))))))))
            : parsed.schema === "cna-local-hotseat-view/v14") && (parsed.own.fixed_units ?? []).some((unit) =>
            unit.requirement_id === command.requirement_id && unit.unit_id === command.unit_ids[0] &&
            unit.location === command.location && unit.recorded_value === command.location &&
            (command.schema !== "cna-local-hotseat-command/v5" || unit.location_kind === command.location_kind));
        if (!exactRecord || (!exactGroup && !exactUnit)) {
          setMapFocus(null);setLiveMap(false);setSnapshot(null);
          setPrepared("needs-refresh");
          setNeedsRefresh(true);
          setError("The runtime response did not show this exact saved placement. Reload the live view before continuing; do not repeat the command.");
          return;
        }
      }
      if (readGate.current.isCurrent(ticket)) {
        if(mapPlacement){
          const focus=confirmedMapPlacement(parsed,mapPlacement.requirement,mapPlacement.cell);
          if(!focus)throw new Error("The runtime response did not show the exact saved map placement. Reload before continuing.");
          setMapFocus(focus);
        }
        setSnapshot(parsed);setLiveMap(true);
        setFreeUnit(""); setFreeCell(""); setSaharanCell(""); setCairoCells({}); setAlexandriaCells({});
        setPrepared(marker);
        setNeedsRefresh(false);
      }
    } catch (cause) {
      if (readGate.current.isCurrent(ticket)) {
        setMapFocus(null);setLiveMap(false);setSnapshot(null);
        setPrepared(null);
        setNeedsRefresh(true);
        setError(cause instanceof Error ? cause.message : "The compiled runtime rejected the local command.");
      }
    } finally {
      if (readGate.current.isCurrent(ticket)) setBridgeBusy(false);
    }
  }

  function prepareFixedGroup(requirementId: string, location: string) {
    if (!snapshot || !requestedSide) return;
    try {
      const command = prepareFixedOpeningGroupCommand(snapshot, requestedSide, requirementId, location, crypto.randomUUID());
      void deliverCommand(command, setPreparedFixedGroup, requirementId);
    } catch (cause) {
      setPreparedFixedGroup(null);
      setError(cause instanceof Error ? cause.message : "The fixed-group command could not be prepared.");
    }
  }

  function prepareFixedUnit(requirementId: string) {
    if (!snapshot || !requestedSide) return;
    try {
      const command = prepareFixedOpeningUnitCommand(snapshot, requestedSide, requirementId, crypto.randomUUID());
      void deliverCommand(command, setPreparedFixedUnit, requirementId);
    } catch (cause) {
      setPreparedFixedUnit(null);
      setError(cause instanceof Error ? cause.message : "The fixed-unit command could not be prepared.");
    }
  }

  async function loadFile(event: ChangeEvent<HTMLInputElement>) {
    const input = event.currentTarget;
    const side = requestedSide;
    const ticket = side ? readGate.current.beginRead(side) : null;
    const file = input.files?.[0];
    setMapFocus(null);setLiveMap(false);setSnapshot(null);
    setError(null);
    setSelectedSplits({});
    setPreparedCommand(null);
    setSelectedSupplyLocations({});
    setPreparedSupplyCommand(null);
    setPreparedReserveCommand(null);
    setSelectedDummyLocations({});
    setPreparedDummyCommand(null);
    setPreparedFixedGroup(null);
    setPreparedFixedUnit(null);
    setNeedsRefresh(false);
    input.value = "";
    if (!file) return;
    if (!side) {
      setError("Choose which side is taking the local handoff before loading a snapshot.");
      return;
    }
    if (file.size > MAX_HOTSEAT_VIEW_BYTES) {
      setError("This file is too large to be a local hotseat snapshot.");
      return;
    }
    try {
      const parsed = parseHotseatSideView(JSON.parse(await file.text()) as unknown, side);
      if (ticket && readGate.current.isCurrent(ticket)) {
        setSnapshot(parsed);
      }
    } catch (cause) {
      if (ticket && readGate.current.isCurrent(ticket)) {
        setError(cause instanceof Error ? cause.message : "This local hotseat snapshot could not be read.");
      }
    }
  }

  function selectSplit(requirementId: string, value: string) {
    setSelectedSplits((current) => ({ ...current, [requirementId]: value }));
    setPreparedCommand(null);
  }

  function selectSupplyLocation(requirementId: string, location: string) {
    setSelectedSupplyLocations((current) => ({ ...current, [requirementId]: location }));
    setPreparedSupplyCommand(null);
  }

  function prepareSupplyCommand(requirementId: string, location: string) {
    if (!snapshot || !requestedSide) return;
    try {
      const command = preparePlayerSupplyGroupCommand(
        snapshot,
        requestedSide,
        requirementId,
        location,
        crypto.randomUUID(),
      );
      void deliverCommand(command, setPreparedSupplyCommand, requirementId);
    } catch (cause) {
      setPreparedSupplyCommand(null);
      setError(cause instanceof Error ? cause.message : "The local supply command could not be prepared.");
    }
  }

  function prepareReserveCommand(candidateId: string) {
    if (!snapshot || !requestedSide) return;
    try {
      const command = prepareConditionalOpeningReserveCommand(
        snapshot,
        requestedSide,
        candidateId,
        crypto.randomUUID(),
      );
      void deliverCommand(command, setPreparedReserveCommand, candidateId);
    } catch (cause) {
      setPreparedReserveCommand(null);
      setError(cause instanceof Error ? cause.message : "The Tobruk reserve command could not be prepared.");
    }
  }

  function prepareDummyCommand(requirementId: string, location: string) {
    if (!snapshot || !requestedSide) return;
    try {
      const command = prepareOpeningDummySupplyGroupCommand(
        snapshot,
        requestedSide,
        requirementId,
        location,
        crypto.randomUUID(),
      );
      void deliverCommand(command, setPreparedDummyCommand, requirementId);
    } catch (cause) {
      setPreparedDummyCommand(null);
      setError(cause instanceof Error ? cause.message : "The local dummy-supply command could not be prepared.");
    }
  }

  function prepareCommand(requirementId: string, value: string) {
    if (!snapshot || !requestedSide) return;
    try {
      const command = prepareFirstLineTruckCommand(
        snapshot,
        requestedSide,
        requirementId,
        value,
        crypto.randomUUID(),
      );
      void deliverCommand(command, setPreparedCommand, requirementId);
    } catch (cause) {
      setPreparedCommand(null);
      setError(cause instanceof Error ? cause.message : "The local command could not be prepared.");
    }
  }

  function prepareBatchCommand() {
    if (!snapshot || !requestedSide) return;
    try {
      const command = prepareFirstLineTruckBatchCommand(
        snapshot,
        requestedSide,
        selectedSplits,
        crypto.randomUUID(),
      );
      void deliverCommand(command, setPreparedCommand, "batch");
    } catch (cause) {
      setPreparedCommand(null);
      setError(cause instanceof Error ? cause.message : "The local command could not be prepared.");
    }
  }

  const sideLabel = requestedSide === "axis" ? "Axis" : requestedSide === "cw" ? "Commonwealth" : null;
  const confirmedGroups = snapshot ? recordedFixedGroupExcerpts(snapshot) : [];
  const confirmedGroupIds = new Set(confirmedGroups.map((group) => group.group_id));
  const pendingTruckSplits = snapshot
    ? snapshot.own.first_line_truck_splits?.filter((split) => split.recorded_value === null) ?? []
    : [];
  const playerSupplyGroups = snapshot?.schema === "cna-local-hotseat-view/v10" || snapshot?.schema === "cna-local-hotseat-view/v11" || snapshot?.schema === "cna-local-hotseat-view/v12" || snapshot?.schema === "cna-local-hotseat-view/v13" || snapshot?.schema === "cna-local-hotseat-view/v14" || snapshot?.schema === "cna-local-hotseat-view/v15" || (snapshot?.schema === "cna-local-hotseat-view/v16" || (snapshot?.schema === "cna-local-hotseat-view/v17" || (snapshot?.schema === "cna-local-hotseat-view/v18" || (snapshot?.schema === "cna-local-hotseat-view/v19" || (snapshot?.schema === "cna-local-hotseat-view/v20" || (snapshot?.schema === "cna-local-hotseat-view/v21" || (snapshot?.schema === "cna-local-hotseat-view/v22" || (snapshot?.schema === "cna-local-hotseat-view/v23" || (snapshot?.schema === "cna-local-hotseat-view/v24" || (snapshot?.schema === "cna-local-hotseat-view/v25" || (snapshot?.schema === "cna-local-hotseat-view/v26" || (snapshot?.schema === "cna-local-hotseat-view/v27" || (snapshot?.schema === "cna-local-hotseat-view/v28" || (snapshot?.schema === "cna-local-hotseat-view/v29" || (snapshot?.schema === "cna-local-hotseat-view/v30" || (snapshot?.schema === "cna-local-hotseat-view/v31" || (snapshot?.schema === "cna-local-hotseat-view/v32" || (snapshot?.schema === "cna-local-hotseat-view/v33" || (snapshot?.schema === "cna-local-hotseat-view/v34" || (snapshot?.schema === "cna-local-hotseat-view/v35" || (snapshot?.schema === "cna-local-hotseat-view/v36" || (snapshot?.schema === "cna-local-hotseat-view/v37" || (snapshot?.schema === "cna-local-hotseat-view/v38" || (snapshot?.schema === "cna-local-hotseat-view/v39" || snapshot?.schema === "cna-local-hotseat-view/v40"))))))))))))))))))))))))
    ? snapshot.own.player_supply_groups
    : [];
  const hasV10View = snapshot?.schema === "cna-local-hotseat-view/v10" || snapshot?.schema === "cna-local-hotseat-view/v11" || snapshot?.schema === "cna-local-hotseat-view/v12" || snapshot?.schema === "cna-local-hotseat-view/v13" || snapshot?.schema === "cna-local-hotseat-view/v14" || snapshot?.schema === "cna-local-hotseat-view/v15" || (snapshot?.schema === "cna-local-hotseat-view/v16" || (snapshot?.schema === "cna-local-hotseat-view/v17" || (snapshot?.schema === "cna-local-hotseat-view/v18" || (snapshot?.schema === "cna-local-hotseat-view/v19" || (snapshot?.schema === "cna-local-hotseat-view/v20" || (snapshot?.schema === "cna-local-hotseat-view/v21" || (snapshot?.schema === "cna-local-hotseat-view/v22" || (snapshot?.schema === "cna-local-hotseat-view/v23" || (snapshot?.schema === "cna-local-hotseat-view/v24" || (snapshot?.schema === "cna-local-hotseat-view/v25" || (snapshot?.schema === "cna-local-hotseat-view/v26" || (snapshot?.schema === "cna-local-hotseat-view/v27" || (snapshot?.schema === "cna-local-hotseat-view/v28" || (snapshot?.schema === "cna-local-hotseat-view/v29" || (snapshot?.schema === "cna-local-hotseat-view/v30" || (snapshot?.schema === "cna-local-hotseat-view/v31" || (snapshot?.schema === "cna-local-hotseat-view/v32" || (snapshot?.schema === "cna-local-hotseat-view/v33" || (snapshot?.schema === "cna-local-hotseat-view/v34" || (snapshot?.schema === "cna-local-hotseat-view/v35" || (snapshot?.schema === "cna-local-hotseat-view/v36" || (snapshot?.schema === "cna-local-hotseat-view/v37" || (snapshot?.schema === "cna-local-hotseat-view/v38" || (snapshot?.schema === "cna-local-hotseat-view/v39" || snapshot?.schema === "cna-local-hotseat-view/v40"))))))))))))))))))))))));
  const openingDummyGroups = snapshot?.schema === "cna-local-hotseat-view/v11" || snapshot?.schema === "cna-local-hotseat-view/v12" || snapshot?.schema === "cna-local-hotseat-view/v13" || snapshot?.schema === "cna-local-hotseat-view/v14" || snapshot?.schema === "cna-local-hotseat-view/v15" || (snapshot?.schema === "cna-local-hotseat-view/v16" || (snapshot?.schema === "cna-local-hotseat-view/v17" || (snapshot?.schema === "cna-local-hotseat-view/v18" || (snapshot?.schema === "cna-local-hotseat-view/v19" || (snapshot?.schema === "cna-local-hotseat-view/v20" || (snapshot?.schema === "cna-local-hotseat-view/v21" || (snapshot?.schema === "cna-local-hotseat-view/v22" || (snapshot?.schema === "cna-local-hotseat-view/v23" || (snapshot?.schema === "cna-local-hotseat-view/v24" || (snapshot?.schema === "cna-local-hotseat-view/v25" || (snapshot?.schema === "cna-local-hotseat-view/v26" || (snapshot?.schema === "cna-local-hotseat-view/v27" || (snapshot?.schema === "cna-local-hotseat-view/v28" || (snapshot?.schema === "cna-local-hotseat-view/v29" || (snapshot?.schema === "cna-local-hotseat-view/v30" || (snapshot?.schema === "cna-local-hotseat-view/v31" || (snapshot?.schema === "cna-local-hotseat-view/v32" || (snapshot?.schema === "cna-local-hotseat-view/v33" || (snapshot?.schema === "cna-local-hotseat-view/v34" || (snapshot?.schema === "cna-local-hotseat-view/v35" || (snapshot?.schema === "cna-local-hotseat-view/v36" || (snapshot?.schema === "cna-local-hotseat-view/v37" || (snapshot?.schema === "cna-local-hotseat-view/v38" || (snapshot?.schema === "cna-local-hotseat-view/v39" || snapshot?.schema === "cna-local-hotseat-view/v40"))))))))))))))))))))))))
    ? snapshot.own.opening_dummy_supply_groups
    : [];
  const openingRailTerminal = snapshot?.schema === "cna-local-hotseat-view/v12" || snapshot?.schema === "cna-local-hotseat-view/v13" || snapshot?.schema === "cna-local-hotseat-view/v14" || snapshot?.schema === "cna-local-hotseat-view/v15" || (snapshot?.schema === "cna-local-hotseat-view/v16" || (snapshot?.schema === "cna-local-hotseat-view/v17" || (snapshot?.schema === "cna-local-hotseat-view/v18" || (snapshot?.schema === "cna-local-hotseat-view/v19" || (snapshot?.schema === "cna-local-hotseat-view/v20" || (snapshot?.schema === "cna-local-hotseat-view/v21" || (snapshot?.schema === "cna-local-hotseat-view/v22" || (snapshot?.schema === "cna-local-hotseat-view/v23" || (snapshot?.schema === "cna-local-hotseat-view/v24" || (snapshot?.schema === "cna-local-hotseat-view/v25" || (snapshot?.schema === "cna-local-hotseat-view/v26" || (snapshot?.schema === "cna-local-hotseat-view/v27" || (snapshot?.schema === "cna-local-hotseat-view/v28" || (snapshot?.schema === "cna-local-hotseat-view/v29" || (snapshot?.schema === "cna-local-hotseat-view/v30" || (snapshot?.schema === "cna-local-hotseat-view/v31" || (snapshot?.schema === "cna-local-hotseat-view/v32" || (snapshot?.schema === "cna-local-hotseat-view/v33" || (snapshot?.schema === "cna-local-hotseat-view/v34" || (snapshot?.schema === "cna-local-hotseat-view/v35" || (snapshot?.schema === "cna-local-hotseat-view/v36" || (snapshot?.schema === "cna-local-hotseat-view/v37" || (snapshot?.schema === "cna-local-hotseat-view/v38" || (snapshot?.schema === "cna-local-hotseat-view/v39" || snapshot?.schema === "cna-local-hotseat-view/v40"))))))))))))))))))))))))
    ? snapshot.own.opening_rail_terminal
    : null;
  const fixedGroups = snapshot
    ? snapshot.own.fixed_groups.map((group) => ({ ...group, recorded: confirmedGroupIds.has(group.id) }))
    : [];

  return (
    <section className="hotseat-view" aria-labelledby="hotseat-view-title" aria-live="polite">
      <div className="hotseat-view-heading">
        <div>
          <p className="eyebrow">{bridgeNonce ? "Private loopback · compiled session" : "Local file · read only"}</p>
          <h2 id="hotseat-view-title">Hotseat setup handoff</h2>
        </div>
        <span className="hotseat-view-status">Start unavailable</span>
      </div>
      <p className="hotseat-view-help">
        {bridgeNonce
          ? "Choose a side, load its current compiled view, and submit an offered choice to the compiled local runtime."
          : "Load a versioned snapshot emitted by the compiled, source-verified session after it is reopened. No save is changed here."}
      </p>
      <div className="hotseat-view-controls">
        <label className="hotseat-view-label" htmlFor="hotseat-view-side">Side taking the handoff</label>
        <select id="hotseat-view-side" className="hotseat-view-select" value={requestedSide} onChange={selectSide} disabled={bridgeBusy}>
          <option value="">Choose a side explicitly</option>
          <option value="axis">Axis</option>
          <option value="cw">Commonwealth</option>
        </select>
        <label className="hotseat-view-label" htmlFor="hotseat-view-file">
          Load {sideLabel ?? "selected-side"} snapshot JSON
        </label>
        <input
          id="hotseat-view-file"
          className="hotseat-view-file"
          type="file"
          accept="application/json,.json"
          disabled={!requestedSide || bridgeBusy}
          onChange={loadFile}
        />
        {bridgeNonce && (
          <button type="button" disabled={!requestedSide || bridgeBusy} onClick={() => void loadLiveView(requestedSide)}>
            Load live compiled session view
          </button>
        )}
        {needsRefresh && bridgeNonce && requestedSide && (
          <button type="button" disabled={bridgeBusy} onClick={() => void loadLiveView(requestedSide)}>
            Reload after uncertain command outcome
          </button>
        )}
      </div>
      {error && <p className="progress-error" role="alert">{error}</p>}
      {bridgeBusy && <p role="status">Submitting the selected choice to the compiled local runtime…</p>}
      {liveMap && snapshot && bridgeNonce && !needsRefresh && !bridgeBusy ? <SourceMap key={snapshot.viewer_side} snapshot={snapshot} nonce={bridgeNonce} focus={mapFocus} onPlace={(id,cell)=>{try{void deliverCommand(prepareAxisFreePlacementCommand(snapshot,snapshot.viewer_side,id,cell,crypto.randomUUID()),setPreparedCommand,id,{requirement:id,cell});}catch(e){setError(e instanceof Error?e.message:"Invalid map placement");}}} onInspect={id=>{setCapabilityUnit(id);if(capabilityDetails.current){capabilityDetails.current.open=true;capabilityDetails.current.scrollIntoView({block:"start"});}void loadNearby(id)}}/> : <section aria-label="Neutral operational map"><HexMap/><p>Load a verified live side to inspect the source map. File snapshots remain read-only.</p></section>}
      {snapshot && (
        <div className="hotseat-view-result">
          <p className="hotseat-view-loaded">Loaded {sideLabel} view · setup is pending.</p>
          <dl className="progress-metrics">
            <div><dt>Own setup records</dt><dd>{snapshot.own.recorded} / {snapshot.own.required}</dd></div>
            <div><dt>Start</dt><dd>Unavailable</dd></div>
          </dl>
          {confirmedGroups.length > 0 && (
            <section className="hotseat-board-excerpt" aria-labelledby="hotseat-board-excerpt-title">
              <div className="hotseat-board-excerpt-heading">
                <div>
                  <p className="eyebrow">Read-only · reopened snapshot</p>
                  <h3 id="hotseat-board-excerpt-title">Recorded setup excerpt</h3>
                </div>
                <span className="hotseat-board-excerpt-label">Recorded entries only</span>
              </div>
              <p className="hotseat-board-excerpt-note">
                This small excerpt reflects recorded fixed-group choices at their verified map hexes. It is not a full map or a terrain/stacking legality preview.
              </p>
              <div className="hotseat-board-excerpt-grid">
                {confirmedGroups.map((group) => (
                  <article className="hotseat-board-tile" key={group.group_id} aria-label={`Recorded setup at map hex ${group.location}`}>
                    <div className="hotseat-board-tile-heading">
                      <span className="hotseat-board-hex">Map hex {group.location}</span>
                      <strong>{group.group_id}</strong>
                    </div>
                    <h4>Pieces recorded here</h4>
                    <ul className="hotseat-board-piece-list">
                      {group.unit_ids.map((unitId) => (
                        <li key={unitId}><code>{unitId}</code><span>{group.location}</span></li>
                      ))}
                    </ul>
                    {group.truck_split && (
                      <div className="hotseat-board-transport">
                        <h4>First-line trucks at this hex</h4>
                        {group.truck_split.recorded ? (
                          <>
                            <p>
                              Recorded pool: {Object.entries(group.truck_split.truck_counts)
                                .map(([kind, count]) => `${count} ${kind}`).join(", ")} · {group.truck_split.motorisation_points} motorisation points
                            </p>
                            <ul className="hotseat-board-piece-list">
                              {group.truck_split.allocations.map((allocation) => (
                                <li key={allocation.unit_id}>
                                  <code>{allocation.unit_id}</code>
                                  <span>{allocation.motorisation_points} motorisation points recorded</span>
                                </li>
                              ))}
                            </ul>
                          </>
                        ) : (
                          <p className="hotseat-board-pending">No first-line truck allocation is recorded here in this snapshot.</p>
                        )}
                      </div>
                    )}
                  </article>
                ))}
              </div>
            </section>
          )}
          <div className="hotseat-view-columns">
            <section aria-labelledby="own-setup-title">
              <h3 id="own-setup-title">Selected side · {sideLabel}</h3>
              {snapshot.own.requirements.length > 0 ? (
                <ul className="hotseat-view-list">
                  {snapshot.own.requirements.map((requirement) => (
                    <li key={requirement.id}>
                      <strong>{requirement.id}</strong>
                      <span>
                        {requirement.recorded_value
                          ? `Recorded at ${requirement.recorded_value}`
                          : `Waiting for a choice · allowed: ${requirement.allowed_values.join(", ")}`}
                      </span>
                    </li>
                  ))}
                </ul>
              ) : <p>No own setup records are listed.</p>}
              {!snapshot.own.opening_completion && (snapshot.schema === "cna-local-hotseat-view/v6" || snapshot.schema === "cna-local-hotseat-view/v7" || snapshot.schema === "cna-local-hotseat-view/v8" || snapshot.schema === "cna-local-hotseat-view/v9" || hasV10View) && (
                <>
                  <h4>Setup readiness · Start unavailable</h4>
                  <ul className="hotseat-view-list">
                    {snapshot.own.readiness_reasons.map((reason) => (
                      <li key={`${reason.code}:${reason.reference_id ?? "coverage"}`}>
                        {reason.code === "modeled_opening_choice_pending" && <>A modeled opening choice is still pending</>}
                        {reason.code === "known_source_choice_unresolved" && <>A source-known opening choice is unresolved</>}
                        {reason.code === "setup_coverage_unverified" && <>Setup coverage is not yet verified</>}
                        {reason.reference_id !== null && <> · <code>{reason.reference_id}</code></>}
                      </li>
                    ))}
                  </ul>
                  <p>
                    Verified coverage: {snapshot.own.setup_coverage.single_unit_supported_rows} / {snapshot.own.setup_coverage.single_unit_deployment_rows} single-unit rows supported,
                    {" "}{snapshot.own.setup_coverage.single_unit_uninterpreted_rows} not interpreted by that path, and
                    {" "}{snapshot.own.setup_coverage.verified_fixed_groups} fixed groups verified. Coverage remains incomplete.
                  </p>
                </>
              )}
              {snapshot.own.fixed_groups.length > 0 && (
                <>
                  <h4>Fixed groups</h4>
                  <ul className="hotseat-view-list">
                    {fixedGroups.map((group) => (
                      <li key={group.id}>
                        <strong>{group.id}</strong>
                        <span>{group.recorded ? `Recorded at ${group.location}` : `Not recorded · expected at ${group.location}`}</span>
                        <span>{group.unit_ids.join(", ")}</span>
                        {group.location_kind === "holding-box" && <span>Off-map region box · {group.unit_ids.length} members</span>}
                        {group.location_kind === "fixed-hex" && group.oa_members && <span>Retained OA roster · {group.unit_ids.length} members{group.id !== "setup.axis.deployment.20.group.location" && "; first-line trucks pending"}</span>}
                        {group.oa_members?.filter((member) => member.assigned_parent !== null).map((member) => <span key={member.unit_id}>OA nominal parent: {member.unit_id} to {member.assigned_parent}</span>)}
                        {group.attachments?.map((attachment) => (
                          <span key={`${group.id}:${attachment.unit_id}`}>
                            Active attachment: {attachment.unit_id} to {attachment.attached_to}; assigned parent: {attachment.assigned_parent}
                          </span>
                        ))}
                        {group.opening_relationships?.map((relationship) => (
                          <span key={`${group.id}:opening:${relationship.unit_id}`}>
                            {relationship.scenario_relation === "assigned" ? "Scenario-assigned" : "Scenario-attached"}: {relationship.unit_id}; active opening parent: {relationship.active_parent}; OA parent: {relationship.oa_assigned_parent ?? "not listed"}
                          </span>
                        ))}
                        {group.starting_attachment_rule && (
                          <span>Starting attachment rule: {group.starting_attachment_rule.reference}</span>
                        )}
                        {(snapshot.schema === "cna-local-hotseat-view/v14" || snapshot.schema === "cna-local-hotseat-view/v15" || (snapshot.schema === "cna-local-hotseat-view/v16" || (snapshot.schema === "cna-local-hotseat-view/v17" || (snapshot.schema === "cna-local-hotseat-view/v18" || (snapshot.schema === "cna-local-hotseat-view/v19" || (snapshot.schema === "cna-local-hotseat-view/v20" || (snapshot.schema === "cna-local-hotseat-view/v21" || (snapshot.schema === "cna-local-hotseat-view/v22" || (snapshot.schema === "cna-local-hotseat-view/v23" || (snapshot.schema === "cna-local-hotseat-view/v24" || (snapshot.schema === "cna-local-hotseat-view/v25" || (snapshot.schema === "cna-local-hotseat-view/v26" || (snapshot.schema === "cna-local-hotseat-view/v27" || (snapshot.schema === "cna-local-hotseat-view/v28" || (snapshot.schema === "cna-local-hotseat-view/v29" || (snapshot.schema === "cna-local-hotseat-view/v30" || (snapshot.schema === "cna-local-hotseat-view/v31" || (snapshot.schema === "cna-local-hotseat-view/v32" || (snapshot.schema === "cna-local-hotseat-view/v33" || (snapshot.schema === "cna-local-hotseat-view/v34" || (snapshot.schema === "cna-local-hotseat-view/v35" || (snapshot.schema === "cna-local-hotseat-view/v36" || (snapshot.schema === "cna-local-hotseat-view/v37" || (snapshot.schema === "cna-local-hotseat-view/v38" || (snapshot.schema === "cna-local-hotseat-view/v39" || snapshot.schema === "cna-local-hotseat-view/v40"))))))))))))))))))))))))) && !group.recorded && (
                          <button type="button" disabled={bridgeBusy} onClick={() => prepareFixedGroup(group.id, group.location)}>
                            {bridgeNonce ? "Confirm this fixed group in the local session" : "Prepare fixed-group command · not applied"}
                          </button>
                        )}
                        {preparedFixedGroup === group.id && (
                          <span role="status">{bridgeNonce ? "The compiled view confirms this group was saved." : "The command file is prepared only; it has not changed the save."}</span>
                        )}
                      </li>
                    ))}
                  </ul>
                  {(snapshot.schema === "cna-local-hotseat-view/v5" || snapshot.schema === "cna-local-hotseat-view/v6" || snapshot.schema === "cna-local-hotseat-view/v7" || snapshot.schema === "cna-local-hotseat-view/v8" || snapshot.schema === "cna-local-hotseat-view/v9" || hasV10View) && pendingTruckSplits.length > 1 && (
                    <>
                      <button
                        type="button"
                        disabled={!pendingTruckSplits.every((split) => selectedSplits[split.requirement_id])}
                        onClick={prepareBatchCommand}
                      >
                        {bridgeNonce ? "Record selected batch in local session" : "Prepare batch command · one transaction · not applied"}
                      </button>
                      {preparedCommand === "batch" && (
                        <p role="status">{bridgeNonce ? "Batch recorded by the compiled runtime; the view was reopened." : "Batch command file prepared in source order. It has not been applied or saved."}</p>
                      )}
                    </>
                  )}
                </>
              )}
              {(snapshot.schema === "cna-local-hotseat-view/v14" || snapshot.schema === "cna-local-hotseat-view/v15" || (snapshot.schema === "cna-local-hotseat-view/v16" || (snapshot.schema === "cna-local-hotseat-view/v17" || (snapshot.schema === "cna-local-hotseat-view/v18" || (snapshot.schema === "cna-local-hotseat-view/v19" || (snapshot.schema === "cna-local-hotseat-view/v20" || (snapshot.schema === "cna-local-hotseat-view/v21" || (snapshot.schema === "cna-local-hotseat-view/v22" || (snapshot.schema === "cna-local-hotseat-view/v23" || (snapshot.schema === "cna-local-hotseat-view/v24" || (snapshot.schema === "cna-local-hotseat-view/v25" || (snapshot.schema === "cna-local-hotseat-view/v26" || (snapshot.schema === "cna-local-hotseat-view/v27" || (snapshot.schema === "cna-local-hotseat-view/v28" || (snapshot.schema === "cna-local-hotseat-view/v29" || (snapshot.schema === "cna-local-hotseat-view/v30" || (snapshot.schema === "cna-local-hotseat-view/v31" || (snapshot.schema === "cna-local-hotseat-view/v32" || (snapshot.schema === "cna-local-hotseat-view/v33" || (snapshot.schema === "cna-local-hotseat-view/v34" || (snapshot.schema === "cna-local-hotseat-view/v35" || (snapshot.schema === "cna-local-hotseat-view/v36" || (snapshot.schema === "cna-local-hotseat-view/v37" || (snapshot.schema === "cna-local-hotseat-view/v38" || (snapshot.schema === "cna-local-hotseat-view/v39" || snapshot.schema === "cna-local-hotseat-view/v40"))))))))))))))))))))))))) && snapshot.own.fixed_units.length > 0 && (
                <>
                  <h4>Fixed opening units</h4>
                  <ul className="hotseat-view-list">
                    {snapshot.own.fixed_units.map((unit) => (
                      <li key={unit.requirement_id}>
                        <strong>{unit.unit_id} · {unit.location}{unit.location_kind === "holding-box" ? " · off-map region box" : ""}</strong>
                        <span>{unit.recorded_value === unit.location ? "Confirmed in the saved setup" : "Not yet confirmed"}</span>
                        {unit.recorded_value === null && (
                          <button type="button" disabled={bridgeBusy} onClick={() => prepareFixedUnit(unit.requirement_id)}>
                            {bridgeNonce ? "Confirm this fixed unit in the local session" : "Prepare fixed-unit command · not applied"}
                          </button>
                        )}
                        {preparedFixedUnit === unit.requirement_id && (
                          <span role="status">{bridgeNonce ? "The compiled view confirms this unit was saved." : "The command file is prepared only; it has not changed the save."}</span>
                        )}
                      </li>
                    ))}
                  </ul>
                </>
              )}
              {snapshot.own.initial_units.length > 0 && (
                <>
                  <h4>{snapshot.own.opening_unit_registry?"Historical seed evidence · not additional promoted counters":"Opening unit details in snapshot"}</h4>
                  <ul className="hotseat-view-list">
                    {snapshot.own.initial_units.map((unit) => (
                      <li key={unit.unit_id}>
                        <strong>{unit.unit_id} · {unit.location}</strong>
                        <span>
                          {unit.nation} · {unit.unit_type} · TOE {unit.current_toe_points}/{unit.maximum_toe_points}
                        </span>
                      </li>
                    ))}
                  </ul>
                </>
              )}
              {(snapshot.schema === "cna-local-hotseat-view/v7" || snapshot.schema === "cna-local-hotseat-view/v8" || snapshot.schema === "cna-local-hotseat-view/v9" || hasV10View) && snapshot.own.opening_headquarters.length > 0 && (
                <>
                  <h4>Opening HQ counters · separate from attached units</h4>
                  <ul className="hotseat-view-list">
                    {snapshot.own.opening_headquarters.map((headquarters) => (
                      <li key={headquarters.unit_id}>
                        <strong>{headquarters.unit_id} · {headquarters.location}</strong>
                        <span>
                          {headquarters.characteristics.echelon} headquarters · current TOE {headquarters.strength.current_toe_points} from explicit opening lines:
                          {" "}{headquarters.strength.weapon_system_points.map((line) => `${line.weapon_id} ${line.points}`).join(", ")}
                        </span>
                        <span>
                          Printed maximum TOE: {printedCell(headquarters.characteristics.maximum_toe)} (retained as printed; not used as current strength)
                        </span>
                        <span>HQ counter only · no subordinate counters included. CPA: {printedCell(headquarters.characteristics.cpa)}.</span>
                        <span>{headquarters.characteristics.assignment_note}</span>
                      </li>
                    ))}
                  </ul>
                </>
              )}
              {(snapshot.own.axis_free_placements || snapshot.own.cw_free_placements) && (() => {
                const pool=(snapshot.own.axis_free_placements || snapshot.own.cw_free_placements)!;
                const records=snapshot.own.requirements;
                const pending=pool.requirements.filter(r=>records.some(q=>q.id===r.id && q.recorded_value===null));
                const occupancy=(cell:string)=>records.filter(q=>q.recorded_value===cell && pool.requirements.some(r=>r.id===q.id)).length;
                return <section><h4>Verified {snapshot.viewer_side === "axis" ? "Axis" : "Commonwealth"} free opening placements</h4><p>Maps {snapshot.viewer_side === "axis" ? "A/B" : "D/E"} safe subset only. Other locations and stacking evidence remain unresolved. Counts reserve at most one stacking point per counter, not actual strength.</p>
                  <label>Unit<select aria-label="Free opening unit" value={freeUnit} onChange={e=>setFreeUnit(e.target.value)}><option value="">Choose unit</option>{pending.map(r=><option key={r.id} value={r.id}>{r.unit_id}</option>)}</select></label>
                  <label>Hex<select aria-label="Free opening hex" value={freeCell} onChange={e=>setFreeCell(e.target.value)}><option value="">Choose hex</option>{Object.entries(pool.cell_limits).filter(([cell,cap])=>occupancy(cell)<cap).map(([cell,cap])=><option key={cell} value={cell}>{cell} ({cap-occupancy(cell)} conservative slots)</option>)}</select></label>
                  <button disabled={!freeUnit || !freeCell || bridgeBusy} onClick={()=>{try { void deliverCommand(prepareAxisFreePlacementCommand(snapshot,snapshot.viewer_side,freeUnit,freeCell,crypto.randomUUID()),setPreparedCommand,freeUnit); } catch(e) {setError(e instanceof Error?e.message:"Invalid free placement");}}}>Confirm free opening placement</button>
                  <ul>{pool.requirements.map(r=><li key={r.id}>{r.unit_id} · {records.find(q=>q.id===r.id)?.recorded_value ?? "Pending"}</li>)}</ul>
                </section>;
              })()}
              {snapshot.own.saharan_opening_placement && (() => {
                const group=snapshot.own.saharan_opening_placement;
                const record=snapshot.own.requirements.find(r=>r.id===group.id);
                return <section><h4>Saharan Detachment opening placement</h4>
                  <p>Choose one verified hex within three of C0716 for all seven counters. Conservative whole-roster subset only; current strength, active attachments, split locations and truck allocation remain unresolved.</p>
                  <ul>{group.members.map(m=><li key={m.unit_id}>{m.unit_id} · {record?.recorded_value ?? "Pending"}{m.nominal_parent ? " · nominal OA parent " + m.nominal_parent : ""}</li>)}</ul>
                  {record?.recorded_value===null && <>
                    <label>Hex<select aria-label="Saharan opening hex" value={saharanCell} onChange={e=>setSaharanCell(e.target.value)}><option value="">Choose hex</option>{group.locations.map(cell=><option key={cell} value={cell}>{cell}</option>)}</select></label>
                    <button disabled={!saharanCell || bridgeBusy} onClick={()=>{try { void deliverCommand(prepareSaharanOpeningPlacementCommand(snapshot,saharanCell,crypto.randomUUID()),setPreparedCommand,group.id); } catch(e) {setError(e instanceof Error?e.message:"Invalid Saharan placement");}}}>Confirm Saharan opening placement</button>
                  </>}
                </section>;
              })()}
              {snapshot.own.cairo_opening_placements && (() => {
                const pool=snapshot.own.cairo_opening_placements;
                return <section><h4>Cairo and Helwan opening placements</h4>
                  <p>Choose a single verified city hex for each roster. The two groups reserve conservative capacity, not actual strength. Australian in-training status is a source fact; instruction battalions and training progress are not modeled.</p>
                  {pool.groups.map(group=>{
                    const record=snapshot.own.requirements.find(r=>r.id===group.id);
                    const cells=group.locations.filter(cell=>pool.groups.filter(g=>g.id!==group.id && snapshot.own.requirements.some(r=>r.id===g.id && r.recorded_value===cell)).reduce((n,g)=>n+g.conservative_sp_ceiling,0)+group.conservative_sp_ceiling<=pool.cell_limits[cell]);
                    const name=group.source_status==="in-training"?"Australian formation":"Cairo independent group";
                    return <section key={group.id}><h5>{name}</h5>
                      <ul>{group.members.map(m=><li key={m.unit_id}>{m.unit_id} · {record?.recorded_value ?? "Pending"}{m.nominal_parent ? " · nominal OA parent " + m.nominal_parent : ""}</li>)}</ul>
                      {record?.recorded_value===null && <>
                        <label>Hex<select aria-label={name+" opening hex"} value={cairoCells[group.id]??""} onChange={e=>setCairoCells(prev=>({...prev,[group.id]:e.target.value}))}><option value="">Choose hex</option>{cells.map(cell=><option key={cell} value={cell}>{cell}</option>)}</select></label>
                        <button disabled={!cells.includes(cairoCells[group.id]??"") || bridgeBusy} onClick={()=>{try { void deliverCommand(prepareCairoOpeningPlacementCommand(snapshot,group.id,cairoCells[group.id],crypto.randomUUID()),setPreparedCommand,group.id); } catch(e) {setError(e instanceof Error?e.message:"Invalid Cairo placement");}}}>Confirm {name} opening placement</button>
                      </>}
                    </section>;
                  })}
                </section>;
              })()}
              {snapshot.own.alexandria_opening_placements && (() => {
                const pool=snapshot.own.alexandria_opening_placements;
                return <section><h4>Alexandria opening placements</h4>
                  <p>Choose one verified city hex for the New Zealand roster and independently for the loose broken-down vehicle marker. Both can share a hex; the marker has zero stacking points. Repair, active attachments, actual strength and truck allocation remain unresolved.</p>
                  {[pool.group,pool.marker].map(item=>{
                    const record=snapshot.own.requirements.find(r=>r.id===item.id);
                    const name="members" in item ? "New Zealand roster" : "Broken-down vehicles";
                    return <section key={item.id}><h5>{name}</h5>
                      {"members" in item ? <ul>{item.members.map(m=><li key={m.unit_id}>{m.unit_id} · {record?.recorded_value ?? "Pending"}{m.nominal_parent ? " · nominal OA parent " + m.nominal_parent : ""}</li>)}</ul> : <ul>{item.contents.map(c=><li key={c.weapon_id}>{c.weapon_id} · {c.toe_points} TOE points · {record?.recorded_value ?? "Pending"}</li>)}</ul>}
                      {record?.recorded_value===null && <>
                        <label>Hex<select aria-label={name+" opening hex"} value={alexandriaCells[item.id]??""} onChange={e=>setAlexandriaCells(prev=>({...prev,[item.id]:e.target.value}))}><option value="">Choose hex</option>{item.locations.map(cell=><option key={cell} value={cell}>{cell}</option>)}</select></label>
                        <button disabled={!item.locations.includes(alexandriaCells[item.id]??"") || bridgeBusy} onClick={()=>{try { void deliverCommand(prepareAlexandriaOpeningPlacementCommand(snapshot,item.id,alexandriaCells[item.id],crypto.randomUUID()),setPreparedCommand,item.id); } catch(e) {setError(e instanceof Error?e.message:"Invalid Alexandria placement");}}}>Confirm {name} opening placement</button>
                      </>}
                    </section>;
                  })}
                </section>;
              })()}
              {snapshot.own.supplemental_fixed_rosters && (
                <section><h4>Supplemental fixed opening rosters</h4>
                  <p>Confirm each existing fixed opening HQ or attachment group, then its remaining OA counters at the same forced hex. Nominal parent relationships only; no strength, active attachments or truck allocations are inferred.</p>
                  {snapshot.own.supplemental_fixed_rosters.map(group=>{
                    const base=snapshot.own.requirements.find(r=>r.id===group.base_requirement_id);
                    const record=snapshot.own.requirements.find(r=>r.id===group.id);
                    return <section key={group.id}><h5>{group.base_unit_ids[0]} · {group.location}</h5>
                      <p>{group.members.length} additional counters · {record?.recorded_value ? "Confirmed" : base?.recorded_value===group.location ? "Ready to confirm" : "Confirm fixed base first"}</p>
                      <ul>{group.members.map(m=><li key={m.unit_id}>{m.unit_id} · {record?.recorded_value ?? "Pending"} · nominal OA parent {m.nominal_parent}</li>)}</ul>
                      {record?.recorded_value===null && <button disabled={base?.recorded_value!==group.location || bridgeBusy} onClick={()=>{try { void deliverCommand(prepareSupplementalFixedRosterCommand(snapshot,snapshot.viewer_side,group.id,crypto.randomUUID()),setPreparedCommand,group.id); } catch(e) {setError(e instanceof Error?e.message:"Invalid supplemental roster");}}}>Confirm supplemental roster at {group.location}</button>}
                    </section>;
                  })}
                </section>
              )}
              {!!snapshot.own.opening_motorisation?.length && <section><h4>Opening motorisation attachment</h4>
                <p>Confirm the source-proven attachments after placement. Surplus attached points do not imply cargo. Pending points still need allocation; prior truck splits record attachments, not verified gun transport.</p>
                {snapshot.own.opening_motorisation.map(row=>{
                  const base=snapshot.own.requirements.find(r=>r.id===row.base_requirement_id);
                  return <section key={row.id}><h5>{row.unit_id} · {row.location}</h5>
                    <p>{row.confirmed?"Confirmed":"Pending confirmation"}: {row.attached_points} of {row.pool_points} attached; {row.transport_points} transporting; {row.nontransport_attached_points} attached without transport; {row.pending_points} {snapshot.own.opening_motorisation_distributions?.some(d=>d.location===row.location && d.allocations!==null)?"allocated in the later distribution":"pending allocation"}.</p>
                    {!row.confirmed && <button disabled={base?.recorded_value!==row.location || bridgeBusy} onClick={()=>{try {void deliverCommand(prepareOpeningMotorisationCommand(snapshot,row.id,crypto.randomUUID()),setPreparedCommand,row.id);} catch(e){setError(e instanceof Error?e.message:"Invalid motorisation confirmation");}}}>Confirm opening motorisation for {row.unit_id}</button>}
                  </section>;
                })}
              </section>}
              {!!snapshot.own.opening_motorisation_distributions?.length && <section><h4>Choose first-line motorisation distribution</h4>
                <p>Allocate the available points to source-proven co-located counters. Minimum allocations serve historical motorisation first. Built-in transport uses no attached points for carrying troops or guns. Optional cargo remains unselected.</p>
                {[...(snapshot.own.opening_motorisation_distributions??[]),...(snapshot.own.remaining_motorisation_distributions??[])].map(row=>{
                  const ready=row.prerequisites.every(p=>{
                    const recorded=snapshot.own.requirements.find(r=>r.id===p.id)?.recorded_value;
                    return typeof recorded==="string"&&(p.value===recorded||("values" in p&&p.values?.includes(recorded))||("recorded" in p&&p.recorded===true));
                  });
                  const location="recorded_location" in row ? row.recorded_location??row.location : row.location;
                  const points=row.recipients.map(r=>Number(distributionInputs[row.id+":"+r.unit_id]??r.minimum_points));
                  const valid=points.every((n,i)=>Number.isSafeInteger(n)&&n>=row.recipients[i].minimum_points&&n<=row.distribution_points)&&points.reduce((a,b)=>a+b,0)===row.distribution_points;
                  return <section key={row.id}><h5>{location} · {row.distribution_points} points to distribute</h5>
                    <p>{row.allocations?"Confirmed":ready?"Ready to allocate":"Confirm required placements and historical priority first"} · {row.previously_attached_points} previously attached</p>
                    {row.allocations?<ul>{row.allocations.map(a=><li key={a.unit_id}>{a.unit_id}: {a.attached_points} attached, {a.transport_points} transporting, {a.nontransport_attached_points} other attached</li>)}</ul>:<>
                      {row.recipients.map(r=><label key={r.unit_id}>{r.unit_id} · minimum {r.minimum_points}<input type="number" aria-label={location+" "+r.unit_id+" points"} min={r.minimum_points} max={row.distribution_points} step={1} disabled={!ready||bridgeBusy} value={distributionInputs[row.id+":"+r.unit_id]??String(r.minimum_points)} onChange={e=>setDistributionInputs(prev=>({...prev,[row.id+":"+r.unit_id]:e.target.value}))}/></label>)}
                      <p>{points.reduce((a,b)=>a+b,0)} / {row.distribution_points} points selected</p>
                      <button disabled={!ready||!valid||bridgeBusy} onClick={()=>{try {void deliverCommand(prepareMotorisationDistributionCommand(snapshot,snapshot.viewer_side,row.id,points,crypto.randomUUID()),setPreparedCommand,row.id);} catch(e){setError(e instanceof Error?e.message:"Invalid distribution");}}}>Confirm motorisation distribution at {location}</button>
                    </>}
                  </section>;
                })}
              </section>}
              {snapshot.own.unattached_motorisation_pools && <section><h4>Unattached supply motorisation</h4>
                <p>Place points in the verified conservative settlement or box subset. Supply cargo is not selected. {snapshot.own.unattached_motorisation_pools.air_facility_exclusion.points} air-facility points are excluded in Land-only mode.</p>
                {snapshot.own.unattached_motorisation_pools.pools.map(row=>{
                  const points=row.locations.map(cell=>Number(unattachedInputs[row.id+":"+cell]??"0"));
                  const valid=points.every(n=>Number.isSafeInteger(n)&&n>=0&&n<=row.points)&&points.reduce((a,b)=>a+b,0)===row.points;
                  return <section key={row.id}><h5>{row.id} · {row.points} points</h5>
                    {row.allocations?<ul>{row.allocations.map(a=><li key={a.location}>{a.location}: {a.points} unattached points</li>)}</ul>:<>
                      {row.locations.map(cell=><label key={cell}>{cell}<input type="number" aria-label={row.id+" "+cell+" points"} min={0} max={row.points} step={1} disabled={bridgeBusy} value={unattachedInputs[row.id+":"+cell]??"0"} onChange={e=>setUnattachedInputs(prev=>({...prev,[row.id+":"+cell]:e.target.value}))}/></label>)}
                      <p>{points.reduce((a,b)=>a+b,0)} / {row.points} points selected</p>
                      <button disabled={!valid||bridgeBusy} onClick={()=>{try {void deliverCommand(prepareUnattachedMotorisationCommand(snapshot,snapshot.viewer_side,row.id,points,crypto.randomUUID()),setPreparedCommand,row.id);} catch(e){setError(e instanceof Error?e.message:"Invalid unattached motorisation");}}}>Confirm unattached motorisation {row.id}</button>
                    </>}
                  </section>;
                })}
              </section>}
              {snapshot.own.opening_completion && (()=>{
                const completion=snapshot.own.opening_completion;
                const unresolved=completion.unresolved_toe.filter(r=>!((snapshot.own.opening_unit_registry?.headquarters_own_component_not_applicable_ids??[]).includes(r.unit_id)));
                const conditionalEvidence=(snapshot.own.opening_unit_registry?.conditional_headquarters_ids?.length??0)+(snapshot.own.opening_unit_registry?.conditional_engineer_ids?.length??0);
                const cargoReady=completion.cargo.prerequisites.every(id=>snapshot.own.requirements.some(r=>r.id===id&&r.recorded_value!==null));
                return <section><h4>Opening readiness · Start unavailable</h4>{(snapshot.schema === "cna-local-hotseat-view/v38" || (snapshot.schema === "cna-local-hotseat-view/v39" || snapshot.schema === "cna-local-hotseat-view/v40"))&&<p>Land-only opening: standalone anti-air counters and source-prohibited AA components are excluded from placements, strength and truck recipients. {snapshot.viewer_side==="axis"&&"Benina’s AA-only deployment row is excluded by mode, not missing a placement."}</p>}
                  <p>{completion.recorded_deployment_rows} / {completion.deployment_rows.length} deployment rows recorded · {completion.required_records-completion.missing_records.length} / {completion.required_records} modeled records · {completion.counter_count-completion.unresolved_toe.length-conditionalEvidence} / {completion.counter_count} verified numeric current TOE{completion.unresolved_toe.length!==unresolved.length?"; "+(completion.unresolved_toe.length-unresolved.length)+" HQ own TOE not applicable":""}{conditionalEvidence>0?"; "+conditionalEvidence+" conditional defensive fallback only":""}.</p>
                  <p>Authoritative unit state: {completion.actual_state.authoritative_unit_count} / {completion.counter_count}; {snapshot.own.opening_logistics?"fully known regular supply units":"regular supply units"}: {completion.actual_state.recorded_regular_supply_count} / {completion.actual_state.expected_regular_supply_count}; dummy markers: {completion.actual_state.confirmed_dummy_count} / {completion.actual_state.expected_dummy_count}.</p>
                  {snapshot.own.opening_capabilities&&(()=>{const rows=snapshot.own.opening_capabilities, units=snapshot.own.opening_toe??[];
                    const index=units.findIndex(r=>r.unit_id===capabilityUnit), selected=rows[index];
                    const allowance=selected&&!(selected[5]&(4|256))?selected[capabilityMotion==="movement"?3:4]:null;
                    const cp=/^[0-9]+$/.test(capabilitySpend)?Number(capabilitySpend):NaN;
                    return <details ref={capabilityDetails}><summary>Opening capability points (confirmed counters)</summary>
                      <p>Allowance before disorganisation, not a legal action guarantee. An opening budget cannot be spent until play begins. Formation pace follows resolved physical attachments, not paper assignments.</p>
                      <label>Capability counter <select aria-label="Capability counter" value={selected?capabilityUnit:""} onChange={e=>{nearbyTicket.current++;setNearby(null);setNearbyTarget("");setNearbyError("");setNearbyBusy(false);setCapabilityUnit(e.target.value)}}><option value="">Select confirmed counter</option>{units.map((u,i)=>rows[i]&&<option key={u.unit_id} value={u.unit_id}>{u.unit_id}</option>)}</select></label>
                      {selected&&<div aria-label="Selected counter capability"><p>Printed CPA {selected[0]}; own movement {selected[1]??"unavailable"}, other {selected[2]??"unavailable"}; formation movement {selected[3]??"unavailable"}, other {selected[4]??"unavailable"}.</p>
                      <p>{[[1,"strength unknown"],[2,"organisation unresolved"],[4,"attached"],[8,"holding box"],[16,"training"],[32,"CPA unresolved"],[64,"immobile"],[128,"motorised"],[256,"formation unresolved"]].filter(([bit])=>selected[5]&Number(bit)).map(([,label])=>label).join(", ")||"allowance resolved"}</p>
                      <label>Expenditure type <select aria-label="Capability expenditure type" value={capabilityMotion} onChange={e=>setCapabilityMotion(e.target.value)}><option value="movement">Movement</option><option value="other">Other</option></select></label>
                      <label>Hypothetical CP <input aria-label="Hypothetical CP" inputMode="numeric" value={capabilitySpend} onChange={e=>setCapabilitySpend(e.target.value)}/></label>
                      <p aria-label="Capability preview">{allowance===null||allowance===undefined?"Preview unavailable: independent formation allowance not resolved.":!Number.isSafeInteger(cp)||cp<0?"Enter a nonnegative whole number.":`Hypothetical allowance ${allowance}; ${Math.max(0,cp-allowance)} disorganisation points. Not executable during opening setup.${cp>0&&(selected[5]&16)?" Expenditure interrupts training.":""}`}</p><div aria-label="Nearby map geography">
                        <p>Source-verified one-hex geometry and conditional terrain/edge costs. No movement permission: occupancy, fuel, stacking, mines, contact and actual weather remain unresolved.</p>
                        {bridgeNonce?<button type="button" disabled={nearbyBusy||!!(selected[5]&(2|4|8))||needsRefresh||bridgeBusy} onClick={()=>void loadNearby(capabilityUnit)}>{nearbyBusy?"Loading nearby hexes…":"Inspect nearby hexes"}</button>:<p>Nearby geography requires a verified live session; imported snapshots do not contain map data.</p>}
                        {nearbyError&&<p role="alert">{nearbyError}</p>}
                        {nearby&&nearby.unit_id===capabilityUnit&&nearby.viewer_side===snapshot.viewer_side&&"session_binding" in snapshot&&nearby.session_binding.snapshot_digest===snapshot.session_binding?.snapshot_digest&&<div>
                          <p>Origin {nearby.origin.id}, {nearby.origin.terrain}; mode {nearby.mode}; route mode {nearby.route_mode}; movement allowance {nearby.movement_allowance??"unresolved"}.</p>
                          <OwnStack stack={nearby.origin_stack} label="Own origin stack"/><OwnSupply stock={nearby.origin_supply} label="Own origin supply"/><SupplyCost tariff={nearby.supply_tariff} affordability={nearby.origin_affordability}/><SupplyRange trace={nearby.supply_trace}/><p>{nearby.holding_box_counters} owner region-box counters omitted from map stacking.</p><label>Nearby hex <select aria-label="Nearby hex" value={nearbyTarget} onChange={e=>setNearbyTarget(e.target.value)}><option value="">Select adjacent hex</option>{nearby.neighbors.map(r=><option key={r.destination.id} value={r.destination.id}>{r.direction} · {r.destination.id} · {r.destination.terrain}</option>)}</select></label>
                          {nearby.neighbors.filter(r=>r.destination.id===nearbyTarget).map(r=><div aria-label="Selected nearby hex" key={r.destination.id}><p>{r.destination.id} · {r.direction} · {r.destination.terrain}{r.seam?" · sheet seam":""}; elevation {r.elevation}{r.higher_hex?" (higher: "+r.higher_hex+")":""}.</p><p>Source edge: {r.features.join(", ")||"no recorded feature"}.</p><p>Terrain-only CP: {r.base_terrain_cp??"conditional or unresolved"} ({r.cost_status}). Not executable.</p>
                          <OwnStack stack={r.own_stack} label="Own destination stack"/><OwnSupply stock={r.own_supply} label="Own destination supply"/><p>ZOC edge: {r.zoc_edge_status} · no opposing control exposed.</p><table aria-label="Hypothetical crossing options"><thead><tr><th>Route</th><th>Normal weather</th><th>Rainstorm</th></tr></thead><tbody>{r.route_options.map(opt=><tr key={opt.route}><td>{opt.route}</td>{[opt.normal,opt.rainstorm].map((c,i)=><td key={i}>{c.status==="hypothetical"?String(c.cp_quarters! / 4)+" CP (conditional)":c.status+" — "+c.reason}</td>)}</tr>)}</tbody></table>
                          <p>Hypothetical costs assume the named weather on both hexes and no other movement charges or prohibitions. Sandstorm is not evaluated. Not executable.</p></div>)}
                        </div>}
                      </div></div>}
                    </details>;})()}
                  {snapshot.own.opening_logistics&&(()=>{const l=snapshot.own.opening_logistics;return <div aria-label="Opening logistics ledger">
                    <h3>Confirmed opening logistics ledger</h3>
                    <p>{l.first_line_points} attached motorisation points ({l.transport_points} transport, {l.nontransport_points} nontransport); {l.unattached_points} unattached. {l.no_extra_cargo_confirmed?"No extra cargo confirmed.":"Extra cargo decision pending."}</p>
                    <p>{l.regular_supply_count} regular supply units; {l.known_fuel_points} known fuel and {l.known_ammo_points} known ammunition points; {l.unknown_ammo_supply_count} supply unit with unknown ammunition. {l.dummy_supply_count} non-spendable dummy markers; {l.repair_count} confirmed repair facilities.</p>
                    {l.unknown_ammo_supply_count>0&&<p>Derna B5925: one regular supply unit, 10 known fuel points, ammunition unknown (not zero or spendable).</p>}
                  </div>;})()}
                  {snapshot.own.opening_unit_registry&&<p>Typed confirmed units: {snapshot.own.opening_unit_registry.confirmed_units} / {snapshot.own.opening_unit_registry.expected_units}; {snapshot.own.opening_unit_registry.counter_strength} verified counter strength, {snapshot.own.opening_unit_registry.headquarters_own_component} verified headquarters own components (not formation totals), {snapshot.own.opening_unit_registry.unknown_strength} unknown strength. {snapshot.own.opening_unit_registry.conditional_normal_one!==undefined&&<> {snapshot.own.opening_unit_registry.conditional_normal_one} conditional defensive fallback entries (not ordinary strength; inactive in setup).</>} {snapshot.own.opening_unit_registry.headquarters_own_component_not_applicable!==undefined && <> {snapshot.own.opening_unit_registry.headquarters_own_component_not_applicable} headquarters with own TOE not applicable (not aggregate strength).</>} {snapshot.own.opening_unit_registry.explicit_active_relations} explicitly source-assigned or attached, {snapshot.own.opening_unit_registry.unresolved_active_relations} {snapshot.own.opening_organisation?"without explicit scenario relationship overrides":"active relations unresolved"}; {snapshot.own.opening_unit_registry.holding_box_units} holding-box counters. Strength-dependent actions remain blocked for unknown or HQ aggregate strength.</p>}
                  {completion.actual_state.unresolved_supply_rows.map(r=><p key={r.source_pointer}>{snapshot.own.opening_logistics?"Partial supply (included in typed ledger)":"Unresolved supply"}: {r.location}, {r.count} unit, {r.fuel_points} fuel, ammunition unverified (printed dash).</p>)}
                  {snapshot.own.opening_organisation&&(()=>{
                    const org=snapshot.own.opening_organisation, units=snapshot.own.opening_toe??[];
                    const ready=org.prerequisites.every(id=>snapshot.own.requirements.some(r=>r.id===id&&r.recorded_value!==null));
                    const dispositions=org.dispositions;
                    const paper=(p:number|string|null)=>typeof p==="number"?units[p]?.unit_id:p===null?"Independent":p==="unknown"?"Unresolved":p+" (not present)";
                    return <section><h5>Starting organisation · paper assignment and physical attachment</h5>
                      <p>Retain source assignments and compulsory attachments, with no additional voluntary attachments. Separate counter placement alone does not create a paper assignment.</p>
                      {dispositions?<><p>{dispositions.filter(([p])=>p!==null&&p!=="unknown").length} assigned; {dispositions.filter(([p])=>p==="unknown").length} paper assignments unresolved; {dispositions.filter(([,a])=>a!==null).length} physically attached; {dispositions.filter(([,,reason])=>reason.endsWith("unresolved")).length} physical attachments unresolved; {dispositions.filter(([,,,training])=>training).length} counters in the source-listed training formation.</p>
                        <details><summary>Current organisation by counter</summary><ul>{dispositions.map(([p,a,reason,training],i)=><li key={units[i].unit_id}>{units[i].unit_id} · assigned: {paper(p)} · attached: {a===null?reason:units[a]?.unit_id+" ("+reason+")"}{training?" · source formation in training":""}</li>)}</ul></details></>:<button disabled={!ready||bridgeBusy} onClick={()=>{try{void deliverCommand(prepareOpeningOrganisationCommand(snapshot,snapshot.viewer_side,crypto.randomUUID()),setPreparedCommand,org.id);}catch(e){setError(e instanceof Error?e.message:"Invalid organisation choice");}}}>Confirm source starting organisation</button>}
                    </section>;
                  })()}
                  {snapshot.own.opening_fleet&&(()=>{const fleet=snapshot.own.opening_fleet, req=snapshot.own.requirements.find(r=>r.id===fleet.id);return <section aria-label="Opening Commonwealth fleet"><h5>Opening Commonwealth fleet</h5>
                    <p>11 ships · undamaged · first sail GT2 OS1. Source permits firing before sailing, but combat ratings are unverified and not executable.</p>
                    {fleet.confirmed?<ul>{fleet.roster.map(r=><li key={r.ship}>{r.ship} · {r.type} · {r.port}</li>)}</ul>:<><p>Select opening ports; all remaining ships stay in Alexandria.</p><label>Valletta assignment <select aria-label="Opening fleet ports" value={fleetChoice} onChange={e=>setFleetChoice(e.target.value)}><option value="">Choose deployment</option>{req?.allowed_values.map(v=><option key={v} value={v}>{v}</option>)}</select></label><button disabled={!req?.allowed_values.includes(fleetChoice)||bridgeBusy} onClick={()=>{try{void deliverCommand(prepareOpeningFleetCommand(snapshot,snapshot.viewer_side,fleetChoice,crypto.randomUUID()),setPreparedCommand,fleet.id);setFleetChoice("");}catch(e){setError(e instanceof Error?e.message:"Invalid fleet choice");}}}>Confirm opening fleet ports</button></>}
                  </section>;})()}
                  <h5>Opening repair facilities</h5>
                  <ul>{completion.repair.facilities.map(f=><li key={f.location}>{f.location}: {f.kind} · {completion.repair.confirmed?"Confirmed":"Pending confirmation"}</li>)}</ul>
                  {!completion.repair.confirmed && <button disabled={bridgeBusy} onClick={()=>{try {void deliverCommand(prepareOpeningCompletionCommand(snapshot,snapshot.viewer_side,"repair",crypto.randomUUID()),setPreparedCommand,completion.repair.id);}catch(e){setError(e instanceof Error?e.message:"Invalid repair confirmation");}}}>Confirm opening repair facilities</button>}
                  <h5>Optional extra opening cargo</h5><p>{completion.cargo.confirmed?"No extra cargo selected":cargoReady?"All motorisation records confirmed; no extra cargo is a legal choice":"Confirm all motorisation allocations first"}.</p>
                  {!completion.cargo.confirmed && <button disabled={!cargoReady||bridgeBusy} onClick={()=>{try {void deliverCommand(prepareOpeningCompletionCommand(snapshot,snapshot.viewer_side,"cargo",crypto.randomUUID()),setPreparedCommand,completion.cargo.id);}catch(e){setError(e instanceof Error?e.message:"Invalid cargo confirmation");}}}>Confirm no extra opening cargo</button>}
                  <details><summary>{completion.missing_records.length} modeled records still pending</summary><ul>{completion.missing_records.map(id=><li key={id}>{id}</li>)}</ul></details>
                  <details><summary>{unresolved.length} unverified TOE records</summary><ul>{unresolved.map(r=><li key={r.unit_id}>{r.unit_id}: {r.reason}</li>)}</ul></details>
                  {completion.reserve_pending.length>0&&<p>Pending source reserve choice: {completion.reserve_pending.join(", ")}</p>}
                  <p>Remaining authoritative state blockers: {completion.source_blockers.join("; ")}.</p>
                </section>;
              })()}
              {snapshot.own.opening_toe && (() => {
                const rows=snapshot.own.opening_toe;
                const refinements=new Map((snapshot.own.opening_toe_refinements??[]).map(r=>[r.unit_id,r]));
                const na=(id:string)=>(snapshot.own.opening_unit_registry?.headquarters_own_component_not_applicable_ids??[]).includes(id);
                const naCount=rows.filter(r=>na(r.unit_id)).length;
                const conditionalHq=snapshot.own.opening_unit_registry?.conditional_headquarters_ids??[];
                const conditionalEngineer=snapshot.own.opening_unit_registry?.conditional_engineer_ids??[];
                const conditional=(id:string)=>conditionalHq.includes(id)||conditionalEngineer.includes(id);
                const conditionalCount=conditionalHq.length+conditionalEngineer.length;
                const verified=rows.filter(r=>r.current_toe_points!==null || refinements.has(r.unit_id)).length;
                const confirmed=rows.filter(r=>r.confirmed_current_toe_points!==null || refinements.get(r.unit_id)?.confirmed_current_toe_points != null).length;
                return <details><summary>Opening TOE strength evidence · {confirmed} confirmed of {verified} verified ({rows.length-verified-naCount-conditionalCount} unresolved{naCount>0?"; "+naCount+" HQ own TOE not applicable":""}{conditionalCount>0?"; "+conditionalCount+" conditional fallback only":""})</summary>
                  <p>Printed maximum is not current strength. Verified source values are confirmed only after matching placement. HQ own components are not whole formation strength. Counts without weapon types do not establish combat readiness. Coastal artillery totals do not identify emplaced points or a new allocation allowance.</p>
                  <ul>{rows.map(r=>{
                    const refined=refinements.get(r.unit_id);
                    const evidence=refined??r;
                    return <li key={r.unit_id}>{r.unit_id} · {evidence.recorded_location ?? "Placement pending"} · printed max {r.printed_maximum_toe ?? "—"} · {na(r.unit_id) ? "HQ own TOE not applicable ("+(r.recorded_location?"confirmed":"placement pending")+")" : conditional(r.unit_id) ? (conditionalHq.includes(r.unit_id)?"HQ":"Engineer")+" conditional normal (1), defensive fallback only; inactive" : evidence.current_toe_points===null ? "Unresolved: "+r.unresolved_reason : (evidence.confirmed_current_toe_points===null ? "Verified pending: " : "Confirmed current: ")+evidence.current_toe_points+" TOE"}{refined?.scope==="headquarters-own-component" ? " · HQ own component only" : ""}{refined ? " · "+refined.basis : ""}{refined && " · "+refined.component_limits.map(c=>c.role+" "+c.current+"/"+(c.maximum??"bound not derived")).join(", ")}{evidence.weapon_system_points.length>0 ? " · "+evidence.weapon_system_points.map(w=>w.weapon_id+" × "+w.points).join(", ") : ""}</li>;
                  })}</ul>
                </details>;
              })()}
              {snapshot.own.opening_harbor && (
                <section><h4>Opening harbor</h4>
                  <p>Tobruk · C4807 · port efficiency level 2</p>
                  <p>San Giorgio blockship present. Starting state only; capacity, combat, and removal not implemented.</p>
                </section>
              )}
              {openingRailTerminal && (
                <>
                  <h4>Verified opening rail terminus</h4>
                  <ul className="hotseat-view-list">
                    <li>
                      <strong>{openingRailTerminal.place_name} · {openingRailTerminal.hex_id}</strong>
                      <span>The scenario identifies this as the railway’s operational end ({openingRailTerminal.rule_reference}).</span>
                      <span>This is a fixed setup fact; no rail route or movement is shown.</span>
                    </li>
                  </ul>
                </>
              )}
              {(snapshot.schema === "cna-local-hotseat-view/v9" || hasV10View) && snapshot.own.scheduled_opening_arrivals.length > 0 && (
                <>
                  <h4>Verified later schedule entries · read-only</h4>
                  <ul className="hotseat-view-list">
                    {snapshot.own.scheduled_opening_arrivals.map((arrival) => (
                      <li key={arrival.event_id}>
                        <strong>{arrival.unit_id} · GT {arrival.game_turn}, OS {arrival.opstage}</strong>
                        <span>
                          {arrival.opening_status === "confirmed_on_map_no_repeat_arrival"
                            ? `Opening placement confirmed at ${arrival.opening_location}; R-096 prevents a second arrival.`
                            : "Opening placement is not yet confirmed."}
                        </span>
                        <span>Schedule event remains unapplied; this view does not advance the clock.</span>
                      </li>
                    ))}
                  </ul>
                </>
              )}
              {snapshot.schema === "cna-local-hotseat-view/v2" && snapshot.own.initial_supplies.length > 0 && (
                <>
                  <h4>Opening supply stock</h4>
                  <ul className="hotseat-view-list">
                    {snapshot.own.initial_supplies.map((supply) => (
                      <li key={supply.inventory_id}>
                        <strong>{supply.inventory_id} · {supply.location}{supply.location_kind === "holding-box" ? " · holding box" : ""}</strong>
                        <span>{supply.kind} · Ammo {supply.ammo_points} · Fuel {supply.fuel_points}</span>
                      </li>
                    ))}
                  </ul>
                </>
              )}
              {(snapshot.schema === "cna-local-hotseat-view/v3" || snapshot.schema === "cna-local-hotseat-view/v4" || snapshot.schema === "cna-local-hotseat-view/v5" || snapshot.schema === "cna-local-hotseat-view/v6" || snapshot.schema === "cna-local-hotseat-view/v7" || snapshot.schema === "cna-local-hotseat-view/v8" || snapshot.schema === "cna-local-hotseat-view/v9" || hasV10View) && snapshot.own.initial_supplies.length > 0 && (
                <>
                  <h4>Opening supply stock</h4>
                  <ul className="hotseat-view-list">
                    {snapshot.own.initial_supplies.map((supply) => (
                      <li key={supply.inventory_id}>
                        <strong>{supply.inventory_id} · {supply.location}{supply.location_kind === "holding-box" ? " · holding box" : ""}</strong>
                        <span>{supply.kind} · Ammo {supply.ammo_points} · Fuel {supply.fuel_points}</span>
                      </li>
                    ))}
                  </ul>
                </>
              )}
              {playerSupplyGroups.length > 0 && (
                <>
                  <h4>Opening regular supply · player location choice</h4>
                  <ul className="hotseat-view-list">
                    {playerSupplyGroups.map((group) => (
                      <li key={group.requirement_id}>
                        <strong>{group.count} counters · Ammo {group.ammo_points} · Fuel {group.fuel_points}</strong>
                        {group.recorded_value === null ? (
                          <>
                            <span>
                              {group.distribution_options.length > 0
                                ? "Not recorded. Choose how the full group is divided among the city cells offered by the current compiled snapshot."
                                : "Not recorded. Choose one of the locations offered by the current compiled snapshot."}
                            </span>
                            <label>
                              {group.distribution_options.length > 0
                                ? "City distribution"
                                : `Location for all ${group.count} counters`}
                              <select
                                value={selectedSupplyLocations[group.requirement_id] ?? ""}
                                onChange={(event) => selectSupplyLocation(group.requirement_id, event.currentTarget.value)}
                              >
                                <option value="">Choose an offered {group.distribution_options.length > 0 ? "distribution" : "location"}</option>
                                {(group.distribution_options.length > 0 ? group.distribution_options : group.location_options).map((choice) => (
                                  <option key={choice} value={choice}>
                                    {group.distribution_options.length > 0
                                      ? choice.replaceAll(".", " · ").replaceAll("x", " × ")
                                      : choice}
                                  </option>
                                ))}
                              </select>
                            </label>
                            <button
                              type="button"
                              disabled={!selectedSupplyLocations[group.requirement_id]}
                              onClick={() => prepareSupplyCommand(group.requirement_id, selectedSupplyLocations[group.requirement_id])}
                            >
                              {bridgeNonce ? "Record supply choice in local session" : "Prepare local command file · not applied"}
                            </button>
                            {preparedSupplyCommand === group.requirement_id && (
                              <p role="status">{bridgeNonce ? "Recorded by the compiled runtime; the view was reopened." : "Command file prepared for local review. It has not been applied or saved; refresh from the compiled runtime after applying it."}</p>
                            )}
                          </>
                        ) : (
                          <span>
                            Recorded in the reopened snapshot {group.distribution_options.length > 0 ? "across the selected city cells" : "at"} {group.recorded_value.replaceAll(".", " · ").replaceAll("x", " × ")}: {group.count} supply counters. A prepared file alone does not record a choice.
                          </span>
                        )}
                      </li>
                    ))}
                  </ul>
                </>
              )}
              {openingDummyGroups.length > 0 && (
                <>
                  <h4>Opening dummy supply · separate non-spendable markers</h4>
                  <ul className="hotseat-view-list">
                    {openingDummyGroups.map((group) => (
                      <li key={group.requirement_id}>
                        <strong>{group.count} dummy markers · no ammo or fuel</strong>
                        {group.recorded_value !== null ? (
                          <span>Recorded at {group.recorded_value}. These markers are not regular supply and cannot be spent.</span>
                        ) : group.location_options.length === 0 ? (
                          <span>Choice unavailable until all three regular opening supply groups are recorded and the proposed cell remains empty.</span>
                        ) : (
                          <>
                            <span>Choose one offered empty Map D cell for this complete group. This does not create regular supply.</span>
                            <label>
                              Location for all {group.count} dummy markers
                              <select
                                value={selectedDummyLocations[group.requirement_id] ?? ""}
                                onChange={(event) => {
                                  setSelectedDummyLocations((current) => ({ ...current, [group.requirement_id]: event.currentTarget.value }));
                                  setPreparedDummyCommand(null);
                                }}
                              >
                                <option value="">Choose an offered location</option>
                                {group.location_options.map((location) => <option key={location} value={location}>{location}</option>)}
                              </select>
                            </label>
                            <button
                              type="button"
                              disabled={!selectedDummyLocations[group.requirement_id]}
                              onClick={() => prepareDummyCommand(group.requirement_id, selectedDummyLocations[group.requirement_id])}
                            >
                              {bridgeNonce ? "Record dummy-group choice in local session" : "Prepare local command file · not applied"}
                            </button>
                            {preparedDummyCommand === group.requirement_id && (
                              <p role="status">{bridgeNonce ? "Recorded by the compiled runtime; the view was reopened." : "Command file prepared for local review only. It has not been applied or saved; refresh from the compiled runtime after applying it."}</p>
                            )}
                          </>
                        )}
                      </li>
                    ))}
                  </ul>
                </>
              )}
              {(snapshot.schema === "cna-local-hotseat-view/v3" || snapshot.schema === "cna-local-hotseat-view/v4" || snapshot.schema === "cna-local-hotseat-view/v5" || snapshot.schema === "cna-local-hotseat-view/v6" || snapshot.schema === "cna-local-hotseat-view/v7" || snapshot.schema === "cna-local-hotseat-view/v8" || snapshot.schema === "cna-local-hotseat-view/v9" || hasV10View) && snapshot.own.conditional_opening_reserve_candidates.length > 0 && (
                <>
                  <h4>Conditional opening reserve</h4>
                  <ul className="hotseat-view-list">
                    {snapshot.own.conditional_opening_reserve_candidates.map((candidate) => (
                      <li key={candidate.candidate_id}>
                        <strong>{candidate.equipment_model} · {candidate.points} points · {candidate.location.place_id}</strong>
                        <span>
                          {candidate.replacement_class} · trained {String(candidate.trained)} · fuelled {String(candidate.fuelled)} · inactive
                        </span>
                        {candidate.selected_alternative === "tobruk-replacement-reserve" ? (
                          <span>
                            Tobruk reserve selected and saved. The two recce replacement points remain unspent and inactive; no unit attachment or regular supply stock was created.
                          </span>
                        ) : (
                          <>
                            <span>Unresolved: {candidate.unresolved_reason}</span>
                            <span>The separate attachment alternative remains unselected and unverified. You may defer this choice.</span>
                            {hasV10View && candidate.alternatives.some((alternative) => alternative.kind === "tobruk-replacement-reserve") && (
                              <button
                                type="button"
                                onClick={() => prepareReserveCommand(candidate.candidate_id)}
                              >
                                {bridgeNonce ? "Choose Tobruk reserve in local session" : "Choose Tobruk reserve · prepare local command file"}
                              </button>
                            )}
                            {preparedReserveCommand === candidate.candidate_id && (
                              <p role="status">{bridgeNonce ? "Choice recorded by the compiled runtime; the view was reopened." : "Command file prepared only. It has not been applied or saved; apply it through the compiled local session command, then reopen and refresh this view."}</p>
                            )}
                          </>
                        )}
                        <span>
                          Source {candidate.rule_reference} · {candidate.source_pointer} · map {candidate.location.hex_id}
                        </span>
                        {(candidate.recipient_identities?.length ?? 0) > 0 && (
                          <>
                            <span>
                              Verified subset of supported fixed opening rows; this list is not complete. Current strength, co-location, and allocation legality remain unverified.
                            </span>
                            <ul>
                              {candidate.recipient_identities?.map((recipient) => (
                                <li key={recipient.unit_id}>
                                  {recipient.unit_id} · {recipient.location_id} · {recipient.oa_formation_id}
                                </li>
                              ))}
                            </ul>
                          </>
                        )}
                        <ul>
                          {candidate.alternatives.map((alternative) => (
                            <li key={alternative.kind}>{alternative.kind} · {alternative.points} points</li>
                          ))}
                        </ul>
                      </li>
                    ))}
                  </ul>
                </>
              )}
              {(snapshot.schema === "cna-local-hotseat-view/v4" || snapshot.schema === "cna-local-hotseat-view/v5" || snapshot.schema === "cna-local-hotseat-view/v6" || snapshot.schema === "cna-local-hotseat-view/v7" || snapshot.schema === "cna-local-hotseat-view/v8" || snapshot.schema === "cna-local-hotseat-view/v9" || hasV10View) && snapshot.own.first_line_truck_splits.length > 0 && (
                <>
                  <h4>First-line truck allocation · player choice</h4>
                  <ul className="hotseat-view-list">
                    {snapshot.own.first_line_truck_splits.map((split) => (
                      <li key={split.requirement_id}>
                        <strong>{split.group_id} · {split.location}</strong>
                        <span>
                          Truck pool: {Object.entries(split.truck_counts).map(([kind, count]) => `${count} ${kind}`).join(", ")} ·
                          {" "}{split.motorisation_points} motorisation points
                        </span>
                        <span>
                          Eligible recipients: {split.recipients.map((recipient) => `${recipient.unit_id} (${recipient.current_toe_points} current TOE)`).join(", ")}
                        </span>
                        <span>
                          {split.recorded_value === null ? "No split selected" : `Recorded split: ${split.recorded_value}`}
                        </span>
                        <ul>
                          {split.choices.map((choice) => (
                            <li key={choice.value}>
                              {(snapshot.schema === "cna-local-hotseat-view/v5" || snapshot.schema === "cna-local-hotseat-view/v6" || snapshot.schema === "cna-local-hotseat-view/v7" || snapshot.schema === "cna-local-hotseat-view/v8" || snapshot.schema === "cna-local-hotseat-view/v9" || hasV10View) && split.recorded_value === null ? (
                                <label>
                                  <input
                                    type="radio"
                                    name={`split-${split.requirement_id}`}
                                    value={choice.value}
                                    checked={selectedSplits[split.requirement_id] === choice.value}
                                    onChange={() => selectSplit(split.requirement_id, choice.value)}
                                  />
                                  {choice.value}: {choice.allocations.map((allocation) => `${allocation.unit_id} ${allocation.motorisation_points}`).join("; ")}
                                </label>
                              ) : (
                                <>{choice.value}: {choice.allocations.map((allocation) => `${allocation.unit_id} ${allocation.motorisation_points}`).join("; ")}</>
                              )}
                            </li>
                          ))}
                        </ul>
                        {(snapshot.schema === "cna-local-hotseat-view/v5" || snapshot.schema === "cna-local-hotseat-view/v6" || snapshot.schema === "cna-local-hotseat-view/v7" || snapshot.schema === "cna-local-hotseat-view/v8" || snapshot.schema === "cna-local-hotseat-view/v9" || hasV10View) && split.recorded_value === null && (
                          <button
                            type="button"
                            disabled={!selectedSplits[split.requirement_id]}
                            onClick={() => prepareCommand(split.requirement_id, selectedSplits[split.requirement_id])}
                          >
                            {bridgeNonce ? "Record choice in local session" : "Prepare command file · not applied"}
                          </button>
                        )}
                        {preparedCommand === split.requirement_id && (
                          <p role="status">{bridgeNonce ? "Choice recorded by the compiled runtime; the view was reopened." : "Command file prepared for local review. It has not been applied or saved."}</p>
                        )}
                      </li>
                    ))}
                  </ul>
                </>
              )}
            </section>
            <section aria-labelledby="opponent-summary-title">
              <h3 id="opponent-summary-title">Other side · coarse readiness</h3>
              <p>
                File-reported, unauthenticated summary: {snapshot.opponent_readiness.recorded} / {snapshot.opponent_readiness.required} records;
                marked {snapshot.opponent_readiness.complete ? "complete" : "incomplete"}.
              </p>
              <p className="hotseat-view-warning">
                This local file is not authentication. Selecting a side is only a display handoff filter;
                it does not prove who supplied the file or its opponent summary.
              </p>
            </section>
          </div>
        </div>
      )}
      <p className="hotseat-view-note">
        {bridgeNonce
          ? "The loopback bridge is local hotseat plumbing, not player authentication. The compiled runtime validates every command against the current save. Start remains unavailable."
          : "This is a read-only local snapshot. It does not enable Start or represent an active game turn. Changing sides or loading another file clears the previous view and any unprepared choice. A prepared command must be passed to the compiled local runtime, which revalidates it against the current save; this screen never applies it."}
      </p>
    </section>
  );
}
