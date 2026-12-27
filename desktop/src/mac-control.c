// One launchd socket request per invocation. All executable paths, options,
// scripts and environment variables come from the administrator installation.
#include <CoreFoundation/CoreFoundation.h>
#include <Security/Security.h>
#include <errno.h>
#include <fcntl.h>
#include <launch.h>
#include <poll.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>

#ifndef CONTROL_DIR
#define CONTROL_DIR "/Library/PrivilegedHelperTools/local.tunnelmend.desktop.control"
#endif

static bool allowed(int fd, uid_t expected, const char *hash) {
    uid_t uid;
    gid_t gid;
    audit_token_t token;
    socklen_t size = sizeof(token);
    if (getpeereid(fd, &uid, &gid) || uid != expected ||
        getsockopt(fd, SOL_LOCAL, LOCAL_PEERTOKEN, &token, &size) ||
        size != sizeof(token) || strlen(hash) != 40 ||
        strspn(hash, "0123456789abcdef") != 40) return false;
    CFDataRef data = CFDataCreate(NULL, (const UInt8 *)&token, sizeof(token));
    if (!data) return false;
    const void *keys[] = { kSecGuestAttributeAudit };
    const void *values[] = { data };
    CFDictionaryRef attrs = CFDictionaryCreate(NULL, keys, values, 1,
        &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
    SecCodeRef guest = NULL;
    SecRequirementRef req = NULL;
    CFStringRef rule = CFStringCreateWithFormat(NULL, NULL, CFSTR("cdhash H\"%s\""), hash);
    // This process exits or execs after exactly one request. Bind to the
    // connecting process's audit token, never a PID supplied in the request.
    return attrs && rule &&
        !SecCodeCopyGuestWithAttributes(NULL, attrs, kSecCSDefaultFlags, &guest) &&
        !SecRequirementCreateWithString(rule, kSecCSDefaultFlags, &req) &&
        !SecCodeCheckValidity(guest, kSecCSDefaultFlags, req);
}

int main(int argc, char **argv) {
    int *sockets = NULL;
    size_t count = 0;
    if (argc != 3 || launch_activate_socket("Control", &sockets, &count) || count != 1)
        return 1;
    struct pollfd listener = { .fd = sockets[0], .events = POLLIN };
    if (poll(&listener, 1, 3000) <= 0) return 0;
    int fd = accept(sockets[0], NULL, NULL);
    close(sockets[0]);
    if (fd < 0) return 0;
    alarm(8);
    if (!allowed(fd, (uid_t)strtoul(argv[1], NULL, 10), argv[2])) return 0;
    char action;
    if (write(fd, "OK\n", 3) != 3 || read(fd, &action, 1) != 1) return 0;
    if (action == '?') return 0;
    if (action != 'N' && action != 'S') return 0;
    if (dup2(fd, 0) < 0 || dup2(fd, 1) < 0 || dup2(fd, 2) < 0) return 1;
    if (fd > 2) close(fd);
    alarm(0);
    char *args[] = {"/bin/sh", CONTROL_DIR "/service.sh",
                    action == 'N' ? "new" : "stop", CONTROL_DIR "/openfortivpn", "-", NULL};
    char *env[] = {"PATH=/usr/bin:/bin:/usr/sbin:/sbin", "HOME=/var/root", "LC_ALL=C", NULL};
    execve(args[0], args, env);
    return 1;
}
