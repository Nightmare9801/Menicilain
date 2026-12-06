#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameOutcome {
    Ongoing,
    VictoryLastStanding,
    VictorySurvived7000,
    VictorySilentFacility,
    DefeatBlackout,
    DefeatMainRoomDestroyed,
}