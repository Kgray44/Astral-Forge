// Only the Windows test binary references this object. No GPU APIs.
#include "read.hpp"

extern "C" int process_lifecycle_fixture(u32 pid, HANDLE input) noexcept {
    Process live(pid, now());
    Process tooNew(pid, live.birth);
    Process invalidPid(0, now());
    bool valid = live.current() && !tooNew.current() && !tooNew.birth && !invalidPid.current();
    // Transfer EOF to the test child while retaining our reference to its process object.
    if (!CloseHandle(input) || !valid)
        return 1;
    if (WaitForSingleObject(live.h, 5000) != WAIT_OBJECT_0)
        return 2;
    return live.current() ? 3 : 0;
}
