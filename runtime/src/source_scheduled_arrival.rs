//! Narrow source-bound adapter for already-deployed later arrivals.
//!
//! R-096 removes a later arrival when the same unit has a verified opening
//! placement. This adapter records that source-backed no-op through the
//! canonical scheduled-effect store; it does not advance the game clock or
//! apply any other arrival.

use cna_clock::event_log::EventLogError;

use crate::schedule_application::{
    SchedulePosition, ScheduledEffect, ScheduledState, apply_scheduled_effect,
};
use crate::session_handoff::SessionState;
use crate::source_setup_contract::VerifiedSetupHotseat;
use crate::{DurableCommandError, DurableEventStore, DurableTransactionReceipt};

/// Record the no-repeat receipt for one R-096 arrival already placed during
/// opening setup.
///
/// Both inputs must be the freshly verified source contract and the replayed
/// session state created under that contract. The schedule store must use the
/// same content bundle and already be at the source-declared due position.
/// The reducer persists a zero-delta event under the exact verified event ID,
/// so replaying it is idempotent and cannot create a second unit or resource.
pub fn apply_confirmed_r096_no_repeat_arrival(
    store: &mut DurableEventStore<ScheduledState>,
    session: &SessionState,
    contract: &VerifiedSetupHotseat,
    event_id: &str,
    expected_version: u64,
) -> Result<DurableTransactionReceipt, DurableCommandError> {
    let arrival = session
        .confirmed_scheduled_opening_arrival(contract, event_id)
        .map_err(|message| invariant_rejection(&message))?;
    if arrival.ruling_reference != "R-096" {
        return Err(invariant_rejection(
            "scheduled opening arrival has no verified R-096 no-repeat ruling",
        ));
    }
    if store.store().bundle_identity() != contract.bundle_identity() {
        return Err(invariant_rejection(
            "scheduled-effect store does not match the verified setup bundle",
        ));
    }

    let due_at = SchedulePosition::new(u64::from(arrival.game_turn), u64::from(arrival.opstage))
        .map_err(|error| invariant_rejection(&error.to_string()))?;
    let effect = ScheduledEffect::no_op(arrival.event_id.clone(), due_at, arrival.unit_id.clone())
        .map_err(DurableCommandError::Event)?;
    apply_scheduled_effect(store, &effect, expected_version)
}

fn invariant_rejection(message: &str) -> DurableCommandError {
    DurableCommandError::Event(EventLogError::InvariantRejected(message.to_owned()))
}
