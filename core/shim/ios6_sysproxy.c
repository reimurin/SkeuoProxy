/*
 * ios6_sysproxy.c - Runtime SCPreferences helper via dlopen/dlsym for
 * jailbroken iOS 6 (root LaunchDaemon). Avoids iOS SDK header availability errors
 * and cannot crash dyld.
 */

#include <CoreFoundation/CoreFoundation.h>
#include <dlfcn.h>
#include <stdlib.h>

typedef void *SPPrefsRef;
typedef SPPrefsRef (*fn_SCPreferencesCreate)(CFAllocatorRef, CFStringRef, CFStringRef);
typedef Boolean (*fn_SCPreferencesLock)(SPPrefsRef, Boolean);
typedef Boolean (*fn_SCPreferencesUnlock)(SPPrefsRef);
typedef CFPropertyListRef (*fn_SCPreferencesGetValue)(SPPrefsRef, CFStringRef);
typedef Boolean (*fn_SCPreferencesPathSetValue)(SPPrefsRef, CFStringRef, CFDictionaryRef);
typedef Boolean (*fn_SCPreferencesCommitChanges)(SPPrefsRef);
typedef Boolean (*fn_SCPreferencesApplyChanges)(SPPrefsRef);

static int set_all_wifi_proxies(int enable, const char *host, int port) {
    void *h = dlopen("/System/Library/Frameworks/SystemConfiguration.framework/SystemConfiguration", RTLD_LAZY);
    if (!h) return -1;

    fn_SCPreferencesCreate pCreate = (fn_SCPreferencesCreate)dlsym(h, "SCPreferencesCreate");
    fn_SCPreferencesLock pLock = (fn_SCPreferencesLock)dlsym(h, "SCPreferencesLock");
    fn_SCPreferencesUnlock pUnlock = (fn_SCPreferencesUnlock)dlsym(h, "SCPreferencesUnlock");
    fn_SCPreferencesGetValue pGet = (fn_SCPreferencesGetValue)dlsym(h, "SCPreferencesGetValue");
    fn_SCPreferencesPathSetValue pPathSet = (fn_SCPreferencesPathSetValue)dlsym(h, "SCPreferencesPathSetValue");
    fn_SCPreferencesCommitChanges pCommit = (fn_SCPreferencesCommitChanges)dlsym(h, "SCPreferencesCommitChanges");
    fn_SCPreferencesApplyChanges pApply = (fn_SCPreferencesApplyChanges)dlsym(h, "SCPreferencesApplyChanges");

    if (!pCreate || !pLock || !pUnlock || !pGet || !pPathSet || !pCommit || !pApply) {
        return -2;
    }

    SPPrefsRef prefs = pCreate(NULL, CFSTR("SkeuoProxy"), NULL);
    if (!prefs) return -3;
    if (!pLock(prefs, true)) {
        CFRelease(prefs);
        return -4;
    }

    CFDictionaryRef services = (CFDictionaryRef)pGet(prefs, CFSTR("NetworkServices"));
    int changed = 0;
    if (services && CFGetTypeID(services) == CFDictionaryGetTypeID()) {
        CFIndex count = CFDictionaryGetCount(services);
        if (count > 0) {
            const void **keys = (const void **)malloc(sizeof(void *) * (size_t)count);
            const void **vals = (const void **)malloc(sizeof(void *) * (size_t)count);
            if (keys && vals) {
                CFDictionaryGetKeysAndValues(services, keys, vals);
                for (CFIndex i = 0; i < count; i++) {
                    CFStringRef key = (CFStringRef)keys[i];
                    CFDictionaryRef svc = (CFDictionaryRef)vals[i];
                    if (!svc || CFGetTypeID(svc) != CFDictionaryGetTypeID()) continue;

                    CFDictionaryRef iface = (CFDictionaryRef)CFDictionaryGetValue(svc, CFSTR("Interface"));
                    if (!iface || CFGetTypeID(iface) != CFDictionaryGetTypeID()) continue;
                    CFStringRef type = (CFStringRef)CFDictionaryGetValue(iface, CFSTR("Type"));
                    if (!type) continue;
                    if (!CFEqual(type, CFSTR("Ethernet")) && !CFEqual(type, CFSTR("IEEE80211"))) continue;

                    CFMutableDictionaryRef proxies = CFDictionaryCreateMutable(
                        NULL, 0, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);

                    int one = 1, zero = 0;
                    CFNumberRef cfEnable = CFNumberCreate(NULL, kCFNumberIntType, enable ? &one : &zero);
                    CFDictionarySetValue(proxies, CFSTR("HTTPEnable"), cfEnable);
                    CFDictionarySetValue(proxies, CFSTR("HTTPSEnable"), cfEnable);
                    CFRelease(cfEnable);

                    if (enable && host) {
                        CFStringRef cfHost = CFStringCreateWithCString(NULL, host, kCFStringEncodingUTF8);
                        CFNumberRef cfPort = CFNumberCreate(NULL, kCFNumberIntType, &port);
                        CFDictionarySetValue(proxies, CFSTR("HTTPProxy"), cfHost);
                        CFDictionarySetValue(proxies, CFSTR("HTTPPort"), cfPort);
                        CFDictionarySetValue(proxies, CFSTR("HTTPSProxy"), cfHost);
                        CFDictionarySetValue(proxies, CFSTR("HTTPSPort"), cfPort);
                        CFRelease(cfHost);
                        CFRelease(cfPort);

                        CFStringRef exArr[] = {
                            CFSTR("localhost"),
                            CFSTR("127.0.0.1"),
                            CFSTR("*.local"),
                            CFSTR("10.*"),
                            CFSTR("172.16.*"),
                            CFSTR("192.168.*")
                        };
                        CFArrayRef exceptions = CFArrayCreate(NULL, (const void **)exArr, 6, &kCFTypeArrayCallBacks);
                        CFDictionarySetValue(proxies, CFSTR("ExceptionsList"), exceptions);
                        CFRelease(exceptions);
                    }

                    CFStringRef path = CFStringCreateWithFormat(NULL, NULL, CFSTR("/NetworkServices/%@/Proxies"), key);
                    if (pPathSet(prefs, path, proxies)) {
                        changed++;
                    }
                    CFRelease(path);
                    CFRelease(proxies);
                }
            }
            if (keys) free(keys);
            if (vals) free(vals);
        }
    }

    int ok = 0;
    if (changed > 0) {
        if (!pCommit(prefs) || !pApply(prefs)) {
            ok = -5;
        }
    }
    pUnlock(prefs);
    CFRelease(prefs);
    return ok;
}

int sp_sys_proxy_enable(const char *host, int port) {
    return set_all_wifi_proxies(1, host, port);
}

int sp_sys_proxy_disable(void) {
    return set_all_wifi_proxies(0, NULL, 0);
}
