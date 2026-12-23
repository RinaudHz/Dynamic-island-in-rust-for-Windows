/* Example: Calling batteryhub_ffi.dll from C / C++
 * Compile with MSVC:
 *   cl /I.. c_example.c ..\batteryhub_ffi.dll.lib
 */
#include <stdio.h>
#include "batteryhub.h"

int main(void) {
    printf("BatteryHub-RS FFI v%s\n", batteryhub_version());

    char* json = batteryhub_poll_json();
    if (json) {
        printf("%s\n", json);
        batteryhub_free_string(json);
    }

    batteryhub_shutdown();
    return 0;
}
