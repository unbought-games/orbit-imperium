import Foundation

enum FleetIssue {
    static let system = OrbitFailure.invalid("ios.fleet.galaxy.response", "The Galaxy response did not match the requested system or lacked a positions array.")
    static let destination = OrbitFailure(site: "ios.fleet.target.changed",
        message: "The target changed. Return to Galaxy, refresh, and choose it again.",
        detail: "ResolveDestination or ResolveMissionSite returned a different target identity, owner, kind, location, or site revision.")
    static let terms = OrbitFailure(site: "ios.fleet.quote.mismatch",
        message: "The server could not confirm this flight. Review the fleet again.",
        detail: "FleetQuote returned a different intent/profile or incomplete flight terms.")

    static func explain(_ error: Error) -> Error {
        guard let original = error as? OrbitFailure, let code = original.serverCode else { return error }
        let message: String
        switch code {
        case "QuoteChanged", "Conflict": message = "The flight terms changed. Review the mission again."
        case "InsufficientShips": message = "The selected ships are no longer available. Update your fleet and review again."
        case "InsufficientResources": message = "There are too few resources for fuel and cargo. Reduce the fleet, speed, or cargo."
        case "CargoCapacity": message = "This cargo exceeds the fleet’s capacity. Add ships or reduce the cargo."
        case "NoFleetSlot": message = "All fleet slots are in use. Wait for a fleet to return."
        case "TargetVacation", "BeginnerProtected": message = "This player is protected. Choose a different target."
        case "ActorVacation": message = "Leave vacation mode before dispatching a fleet."
        case "HoldingUnavailable": message = "Choose an ally or friend who allows defending fleets."
        case "NoHarvestTarget", "PositionOccupied", "NotFound": message = "The target is no longer available. Return to Galaxy and choose another."
        case "PrerequisiteMissing": message = "Your empire does not meet this mission’s requirements. Check your research or choose another mission."
        case "InvalidInput": message = "This fleet cannot perform the mission as configured. Check the ships, cargo, and destination."
        default: return original
        }
        return OrbitFailure(site: original.site, message: message, detail: original.detail, status: original.status, serverCode: code)
    }
}
