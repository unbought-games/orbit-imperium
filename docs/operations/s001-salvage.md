# Andromeda salvage opening

Requires the S001 opening and Vigil installations, migrations 0083–0085, a running worker and the existing fleet rules. Schema installation creates no debris or fleets. Use the released season image’s `orbit` binary with its normal database configuration.

```sh
U=d0cc4915-5e59-4b1b-a223-df1e2048ef18
E=$(orbit opening status "$U" | jq -er '.epoch')
orbit opening-bell status --universe "$U" --epoch "$E" | jq -e '.installation.vigil and .installation.recruiter'
orbit opening-salvage install --universe "$U" --epoch "$E"
orbit opening schedule "$U" "$E" salvage "${SALVAGE_AT:?set the approved December 13 RFC3339 release instant}"
orbit opening-salvage status --universe "$U" --epoch "$E"
```

After the scheduled instant the worker checks each minute. For an immediate repeatable pass and a read-only check:

```sh
orbit opening-salvage advance --universe "$U" --epoch "$E"
orbit opening-salvage status --universe "$U" --epoch "$E" |
  jq -e '.installed and .beat == "salvage" and .fields > 0 and .sample_buoy.station_present'
```

The sample buoy gives an ordinary public field and its recorded station address. Observe the field in Galaxy without sending a recycler. With no recently active human, the first relief claim can create the first pair.

The first seven daily waves place starter deposits within one system of a human planet and larger deposits five to ten systems away. An active empire has recorded presence in the past seven days. Late arrivals can claim once from the salvage log. Grants go to the empire’s first planet in coordinate order. An eight-hour supply shift selects a station and submits a loaded transport from Vigil through the existing faction order controller. Loss of the escort, fuel or cargo can prevent departure. Inspect the ordinary fleet and report data for completed flights.

Each human’s first positive harvest of a distinct field records a private draw. Each of the three pieces occupies 16 of 256 possible outcomes. A find enters the captain’s inventory when that flight returns. No grant or manual depletion is needed for live verification. The disposable PostgreSQL rehearsal runs under the existing `world_edit` suite.
