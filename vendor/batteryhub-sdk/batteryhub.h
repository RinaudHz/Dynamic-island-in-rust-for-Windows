#ifndef BATTERYHUB_H
#define BATTERYHUB_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/** Opaque handle to a background BatteryHub monitor service. */
typedef struct BatteryHubMonitor BatteryHubMonitor;

/**
 * Callback invoked whenever a poll finishes.
 * `json_utf8` is a null-terminated UTF-8 JSON StatusSnapshot string valid only during the callback.
 */
typedef void (*BatteryHubCallback)(const char* json_utf8, void* user_data);

/** Returns the static library version string (do NOT free). */
const char* batteryhub_version(void);

/**
 * Polls all connected wireless devices synchronously and returns a UTF-8 JSON StatusSnapshot.
 * Caller MUST free the returned string with `batteryhub_free_string`.
 */
char* batteryhub_poll_json(void);

/**
 * Dumps all enumerated HID collections for diagnostics.
 * Caller MUST free the returned string with `batteryhub_free_string`.
 */
char* batteryhub_dump_hid(void);

/** Frees any string returned by `batteryhub_*` functions. */
void batteryhub_free_string(char* ptr);

/** Cleanly releases background native driver sessions (e.g. AirPods AAP). */
void batteryhub_shutdown(void);

/**
 * Creates a background monitor handle.
 * @param poll_interval_secs Polling interval in seconds (0 = default 60s, clamped to 5..3600).
 * @param demo_mode If true, uses synthetic demo devices instead of querying hardware.
 */
BatteryHubMonitor* batteryhub_monitor_create(uint64_t poll_interval_secs, bool demo_mode);

/** Registers an update callback on the monitor. */
void batteryhub_monitor_set_callback(
    BatteryHubMonitor* monitor,
    BatteryHubCallback cb,
    void* user_data);

/** Starts background polling. */
void batteryhub_monitor_start(BatteryHubMonitor* monitor);

/** Stops background polling. */
void batteryhub_monitor_stop(BatteryHubMonitor* monitor);

/** Triggers an immediate refresh. */
void batteryhub_monitor_refresh(BatteryHubMonitor* monitor);

/**
 * Returns the latest cached JSON snapshot from the monitor.
 * Caller MUST free the returned string with `batteryhub_free_string`.
 */
char* batteryhub_monitor_get_json(const BatteryHubMonitor* monitor);

/** Stops and frees a monitor handle. */
void batteryhub_monitor_destroy(BatteryHubMonitor* monitor);

#ifdef __cplusplus
}
#endif

#endif /* BATTERYHUB_H */
