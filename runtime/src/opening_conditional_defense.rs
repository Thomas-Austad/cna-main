//! Conservative future guard for printed conditional (1) defense, §3.4,
//! chart parenthesis note, and E-019/23.11. No combat command calls this guard.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConditionalDefenseStatus {
    NoAuthenticatedAttack,
    Ineligible,
    UnavailableUnresolvedState,
    EligibleFallbackOne,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConditionalSubject {
    Headquarters,
    Engineer,
}

// Only the not-authenticated context exists in opening setup. Positive
// authority must eventually be supplied by the real combat reducer, not UI.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AttackContext {
    NoAuthenticatedAttack,
    Offensive,
    VerifiedDefensiveAttack,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FriendlyPresence {
    NoCombatOrOrdinaryRating, // No ordinary rating on any present unit; replacement points do not suppress.
    CombatNoOrdinaryRating,
    OrdinaryRatingWithAmmo,
    OrdinaryRatingWithoutAmmo, // §3.4 vs chart note; no positive adjudication.
    Unresolved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ConditionalContext {
    pub attack: AttackContext,
    pub resolved_on_map: bool,
    pub bare_hq: bool,
    pub friendly: FriendlyPresence,
}

pub(crate) fn evaluate(
    subject: ConditionalSubject,
    cx: ConditionalContext,
) -> ConditionalDefenseStatus {
    use ConditionalDefenseStatus::*;
    match cx.attack {
        AttackContext::NoAuthenticatedAttack => return NoAuthenticatedAttack,
        AttackContext::Offensive => return Ineligible,
        AttackContext::VerifiedDefensiveAttack => (),
    }
    if !cx.resolved_on_map || cx.friendly == FriendlyPresence::Unresolved {
        return UnavailableUnresolvedState;
    }
    if subject == ConditionalSubject::Headquarters && !cx.bare_hq {
        return Ineligible;
    }
    match (subject, cx.friendly) {
        (_, FriendlyPresence::NoCombatOrOrdinaryRating) => EligibleFallbackOne,
        (ConditionalSubject::Headquarters, FriendlyPresence::CombatNoOrdinaryRating) => {
            EligibleFallbackOne
        }
        (ConditionalSubject::Headquarters, FriendlyPresence::OrdinaryRatingWithoutAmmo) => {
            UnavailableUnresolvedState
        }
        (_, FriendlyPresence::Unresolved) => UnavailableUnresolvedState,
        _ => Ineligible,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fallback_one_requires_authenticated_defense_and_specific_presence() {
        use AttackContext::*;
        use ConditionalDefenseStatus::*;
        use ConditionalSubject::*;
        use FriendlyPresence::*;
        let cx = ConditionalContext {
            attack: VerifiedDefensiveAttack,
            resolved_on_map: true,
            bare_hq: true,
            friendly: NoCombatOrOrdinaryRating,
        };
        for subject in [Headquarters, Engineer] {
            assert_eq!(evaluate(subject, cx), EligibleFallbackOne);
            assert_eq!(
                evaluate(
                    subject,
                    ConditionalContext {
                        attack: AttackContext::NoAuthenticatedAttack,
                        ..cx
                    }
                ),
                ConditionalDefenseStatus::NoAuthenticatedAttack
            );
            assert_eq!(
                evaluate(
                    subject,
                    ConditionalContext {
                        attack: Offensive,
                        ..cx
                    }
                ),
                Ineligible
            );
            assert_eq!(
                evaluate(
                    subject,
                    ConditionalContext {
                        resolved_on_map: false,
                        ..cx
                    }
                ),
                UnavailableUnresolvedState
            );
            assert_eq!(
                evaluate(
                    subject,
                    ConditionalContext {
                        friendly: Unresolved,
                        ..cx
                    }
                ),
                UnavailableUnresolvedState
            );
            assert_eq!(
                evaluate(
                    subject,
                    ConditionalContext {
                        friendly: OrdinaryRatingWithAmmo,
                        ..cx
                    }
                ),
                Ineligible
            );
        }
        assert_eq!(
            evaluate(
                Headquarters,
                ConditionalContext {
                    bare_hq: false,
                    ..cx
                }
            ),
            Ineligible
        );
        assert_eq!(
            evaluate(
                Headquarters,
                ConditionalContext {
                    friendly: CombatNoOrdinaryRating,
                    ..cx
                }
            ),
            EligibleFallbackOne
        );
        assert_eq!(
            evaluate(
                Headquarters,
                ConditionalContext {
                    friendly: OrdinaryRatingWithoutAmmo,
                    ..cx
                }
            ),
            UnavailableUnresolvedState
        );
        assert_eq!(
            evaluate(
                Engineer,
                ConditionalContext {
                    friendly: CombatNoOrdinaryRating,
                    ..cx
                }
            ),
            Ineligible
        );
        assert_eq!(
            evaluate(
                Engineer,
                ConditionalContext {
                    friendly: OrdinaryRatingWithoutAmmo,
                    ..cx
                }
            ),
            Ineligible
        );
    }
}
