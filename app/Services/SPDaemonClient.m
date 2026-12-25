#import "SPDaemonClient.h"
#import "../Models/SPNodeStore.h"
#include <arpa/inet.h>
#include <netinet/in.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <unistd.h>

static const char *kControlHost = "127.0.0.1";
static const int kControlPort = 19090;

@implementation SPDaemonClient

+ (instancetype)sharedClient {
    static SPDaemonClient *instance = nil;
    static dispatch_once_t onceToken;
    dispatch_once(&onceToken, ^{
        instance = [[SPDaemonClient alloc] init];
    });
    return instance;
}

- (void)sendMethod:(NSString *)method
              path:(NSString *)path
              body:(NSData *)body
        completion:(void (^)(NSInteger statusCode, NSDictionary *json, NSError *error))completion {
    dispatch_async(dispatch_get_global_queue(DISPATCH_QUEUE_PRIORITY_DEFAULT, 0), ^{
        NSInteger statusCode = 0;
        NSDictionary *parsed = nil;
        NSError *outErr = nil;

        int fd = socket(AF_INET, SOCK_STREAM, 0);
        if (fd < 0) {
            outErr = [NSError errorWithDomain:@"SPDaemon" code:1 userInfo:@{NSLocalizedDescriptionKey: @"socket() failed"}];
        } else {
            struct timeval tv;
            tv.tv_sec = 4;
            tv.tv_usec = 0;
            setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof(tv));
            setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &tv, sizeof(tv));

            struct sockaddr_in addr;
            memset(&addr, 0, sizeof(addr));
            addr.sin_family = AF_INET;
            addr.sin_port = htons(kControlPort);
            inet_pton(AF_INET, kControlHost, &addr.sin_addr);

            if (connect(fd, (struct sockaddr *)&addr, sizeof(addr)) != 0) {
                outErr = [NSError errorWithDomain:@"SPDaemon" code:2 userInfo:@{NSLocalizedDescriptionKey: @"无法连接本地内核"}];
            } else {
                NSUInteger bodyLen = body ? body.length : 0;
                NSString *reqHead = [NSString stringWithFormat:
                                     @"%@ %@ HTTP/1.1\r\nHost: 127.0.0.1:%d\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: %lu\r\nConnection: close\r\n\r\n",
                                     method, path, kControlPort, (unsigned long)bodyLen];
                NSData *headData = [reqHead dataUsingEncoding:NSUTF8StringEncoding];
                send(fd, headData.bytes, headData.length, 0);
                if (bodyLen > 0) {
                    const uint8_t *ptr = (const uint8_t *)body.bytes;
                    NSUInteger sent = 0;
                    while (sent < bodyLen) {
                        ssize_t s = send(fd, ptr + sent, bodyLen - sent, 0);
                        if (s <= 0) break;
                        sent += (NSUInteger)s;
                    }
                }

                NSMutableData *resp = [NSMutableData data];
                char buf[4096];
                ssize_t n;
                while ((n = recv(fd, buf, sizeof(buf), 0)) > 0) {
                    [resp appendBytes:buf length:(NSUInteger)n];
                }

                NSString *raw = [[NSString alloc] initWithData:resp encoding:NSUTF8StringEncoding];
                NSRange sep = raw ? [raw rangeOfString:@"\r\n\r\n"] : NSMakeRange(NSNotFound, 0);
                if (sep.location != NSNotFound) {
                    NSString *headerPart = [raw substringToIndex:sep.location];
                    NSString *bodyPart = [raw substringFromIndex:(sep.location + 4)];
                    NSArray *parts = [headerPart componentsSeparatedByString:@" "];
                    if (parts.count >= 2) {
                        statusCode = [parts[1] integerValue];
                    }
                    NSData *jsonData = [bodyPart dataUsingEncoding:NSUTF8StringEncoding];
                    if (jsonData.length > 0) {
                        id obj = [NSJSONSerialization JSONObjectWithData:jsonData options:0 error:nil];
                        if ([obj isKindOfClass:[NSDictionary class]]) {
                            parsed = (NSDictionary *)obj;
                        }
                    }
                } else {
                    outErr = [NSError errorWithDomain:@"SPDaemon" code:3 userInfo:@{NSLocalizedDescriptionKey: @"无效内核响应"}];
                }
            }
            close(fd);
        }

        if (completion) {
            dispatch_async(dispatch_get_main_queue(), ^{
                completion(statusCode, parsed, outErr);
            });
        }
    });
}

- (NSString *)buildURIFromNode:(SPNode *)node {
    if (!node || !node.host.length || node.port <= 0) return nil;
    if (node.protocol == SPProtocolReality || node.protocol == SPProtocolVLESS) {
        NSString *sec = (node.protocol == SPProtocolReality) ? @"reality" : (node.security ?: @"none");
        NSString *flowPart = node.flow.length ? [NSString stringWithFormat:@"&flow=%@", node.flow] : @"";
        return [NSString stringWithFormat:@"vless://%@@%@:%ld?security=%@&sni=%@&pbk=%@&sid=%@&fp=%@%@&type=tcp#%@",
                node.uuid ?: @"", node.host, (long)node.port, sec,
                node.sni ?: @"", node.publicKey ?: @"", node.shortId ?: @"",
                node.fingerprint ?: @"chrome",
                flowPart,
                [node.name stringByAddingPercentEscapesUsingEncoding:NSUTF8StringEncoding] ?: @"Node"];
    }
    if (node.protocol == SPProtocolShadowsocks) {
        NSString *cred = [NSString stringWithFormat:@"%@:%@", node.method ?: @"chacha20-ietf-poly1305", node.password ?: @""];
        NSString *b64 = [self base64StringFromData:[cred dataUsingEncoding:NSUTF8StringEncoding]];
        return [NSString stringWithFormat:@"ss://%@@%@:%ld#%@",
                b64, node.host, (long)node.port,
                [node.name stringByAddingPercentEscapesUsingEncoding:NSUTF8StringEncoding] ?: @"SS"];
    }
    if (node.protocol == SPProtocolShadowsocksR) {
        NSString *pwB64 = [self base64URLFromString:(node.password ?: @"")];
        NSString *rmB64 = [self base64URLFromString:(node.name ?: @"SSR")];
        NSString *inner = [NSString stringWithFormat:@"%@:%ld:%@:%@:%@:%@/?remarks=%@",
                           node.host, (long)node.port,
                           node.ssrProtocol ?: @"origin",
                           node.method ?: @"aes-256-cfb",
                           node.ssrObfs ?: @"plain",
                           pwB64, rmB64];
        return [NSString stringWithFormat:@"ssr://%@", [self base64URLFromString:inner]];
    }
    return nil;
}

- (NSString *)base64StringFromData:(NSData *)data {
    static const char tbl[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    const uint8_t *bytes = (const uint8_t *)data.bytes;
    NSUInteger len = data.length;
    NSMutableString *out = [NSMutableString stringWithCapacity:((len + 2) / 3) * 4];
    for (NSUInteger i = 0; i < len; i += 3) {
        uint32_t v = ((uint32_t)bytes[i]) << 16;
        if (i + 1 < len) v |= ((uint32_t)bytes[i + 1]) << 8;
        if (i + 2 < len) v |= bytes[i + 2];
        [out appendFormat:@"%c%c%c%c",
         tbl[(v >> 18) & 63],
         tbl[(v >> 12) & 63],
         (i + 1 < len) ? tbl[(v >> 6) & 63] : '=',
         (i + 2 < len) ? tbl[v & 63] : '='];
    }
    return out;
}

- (NSString *)base64URLFromString:(NSString *)str {
    NSString *s = [self base64StringFromData:[str dataUsingEncoding:NSUTF8StringEncoding]];
    s = [s stringByReplacingOccurrencesOfString:@"+" withString:@"-"];
    s = [s stringByReplacingOccurrencesOfString:@"/" withString:@"_"];
    s = [s stringByReplacingOccurrencesOfString:@"=" withString:@""];
    return s;
}

- (void)syncNodes:(NSArray *)nodes completion:(void (^)(BOOL ok))completion {
    NSMutableArray *lines = [NSMutableArray array];
    for (SPNode *n in nodes) {
        NSString *u = [self buildURIFromNode:n];
        if (u.length) [lines addObject:u];
    }
    NSData *body = [[lines componentsJoinedByString:@"\n"] dataUsingEncoding:NSUTF8StringEncoding];
    [self sendMethod:@"POST" path:@"/nodes/sync" body:body completion:^(NSInteger code, NSDictionary *json, NSError *error) {
        if (completion) completion(!error && code == 200);
    }];
}

- (void)startWithNode:(SPNode *)node completion:(void (^)(BOOL ok, NSString *errorMessage))completion {
    NSString *uri = [self buildURIFromNode:node];
    NSData *body = uri ? [uri dataUsingEncoding:NSUTF8StringEncoding] : nil;
    [self sendMethod:@"POST" path:@"/start" body:body completion:^(NSInteger code, NSDictionary *json, NSError *error) {
        if (error) {
            if (completion) completion(NO, @"后台内核未响应（127.0.0.1:19090）");
            return;
        }
        BOOL ok = (code == 200) && [json[@"ok"] boolValue];
        NSString *msg = ok ? nil : (json[@"error"] ?: @"启动失败");
        if (completion) completion(ok, msg);
    }];
}

- (void)stopWithCompletion:(void (^)(BOOL ok))completion {
    [self sendMethod:@"POST" path:@"/stop" body:nil completion:^(NSInteger code, NSDictionary *json, NSError *error) {
        if (completion) completion(!error && code == 200);
    }];
}

- (void)parseURI:(NSString *)uri completion:(void (^)(SPNode *node, NSString *errorMessage))completion {
    NSData *body = [uri dataUsingEncoding:NSUTF8StringEncoding];
    [self sendMethod:@"POST" path:@"/parse" body:body completion:^(NSInteger code, NSDictionary *json, NSError *error) {
        if (error || code != 200 || ![json[@"ok"] boolValue]) {
            NSString *msg = error ? @"内核未运行，无法解析 URI" : (json[@"error"] ?: @"URI 格式无效");
            if (completion) completion(nil, msg);
            return;
        }
        if (completion) completion([SPNodeStore nodeFromDictionary:json], nil);
    }];
}

- (void)pingNode:(SPNode *)node completion:(void (^)(BOOL ok, NSInteger rttMs, NSString *errorMessage))completion {
    if (!node || !node.host.length || node.port <= 0) {
        if (completion) completion(NO, -1, @"请先选择节点");
        return;
    }
    NSString *hp = [NSString stringWithFormat:@"%@:%ld", node.host, (long)node.port];
    [self sendMethod:@"POST" path:@"/ping" body:[hp dataUsingEncoding:NSUTF8StringEncoding]
          completion:^(NSInteger code, NSDictionary *json, NSError *error) {
        if (error || code != 200 || ![json[@"ok"] boolValue]) {
            if (completion) completion(NO, -1, json[@"error"] ?: @"连接超时");
            return;
        }
        if (completion) completion(YES, [json[@"rtt_ms"] integerValue], nil);
    }];
}

- (void)pingProxyURL:(NSString *)url completion:(void (^)(BOOL ok, NSInteger rttMs, NSInteger statusCode, NSString *errorMessage))completion {
    NSString *target = url.length ? url : @"http://www.gstatic.com/generate_204";
    [self sendMethod:@"POST" path:@"/ping_url" body:[target dataUsingEncoding:NSUTF8StringEncoding]
          completion:^(NSInteger code, NSDictionary *json, NSError *error) {
        if (error || code != 200 || ![json[@"ok"] boolValue]) {
            if (completion) completion(NO, -1, 0, json[@"error"] ?: @"链路超时或无响应");
            return;
        }
        if (completion) completion(YES, [json[@"rtt_ms"] integerValue], [json[@"status"] integerValue], nil);
    }];
}

- (void)setSystemProxyEnabled:(BOOL)enabled completion:(void (^)(BOOL ok, NSString *errorMessage))completion {
    NSData *body = [(enabled ? @"system_http" : @"off") dataUsingEncoding:NSUTF8StringEncoding];
    [self sendMethod:@"POST" path:@"/mode" body:body completion:^(NSInteger code, NSDictionary *json, NSError *error) {
        BOOL ok = !error && code == 200 && [json[@"ok"] boolValue];
        if (completion) completion(ok, ok ? nil : (json[@"error"] ?: @"设置失败"));
    }];
}

- (void)fetchStatusWithCompletion:(void (^)(BOOL alive, BOOL running, BOOL sysProxy, NSInteger rulesCount, unsigned long long rxBytes, unsigned long long txBytes))completion {
    [self sendMethod:@"GET" path:@"/status" body:nil completion:^(NSInteger code, NSDictionary *json, NSError *error) {
        if (error || code != 200 || !json) {
            if (completion) completion(NO, NO, NO, 0, 0, 0);
            return;
        }
        BOOL running = [json[@"running"] boolValue];
        BOOL sysProxy = [json[@"system_proxy"] boolValue];
        NSInteger rules = [json[@"rules"] integerValue];
        unsigned long long rx = [json[@"rx_bytes"] unsignedLongLongValue];
        unsigned long long tx = [json[@"tx_bytes"] unsignedLongLongValue];
        if (completion) completion(YES, running, sysProxy, rules, rx, tx);
    }];
}

- (void)fetchGroupsWithCompletion:(void (^)(BOOL ok, NSInteger totalRules, NSArray *groups))completion {
    [self sendMethod:@"GET" path:@"/groups" body:nil completion:^(NSInteger code, NSDictionary *json, NSError *error) {
        if (error || code != 200 || ![json[@"ok"] boolValue]) {
            if (completion) completion(NO, 0, @[]);
            return;
        }
        if (completion) completion(YES, [json[@"total_rules"] integerValue], json[@"groups"] ?: @[]);
    }];
}

- (void)selectTarget:(NSString *)target forGroup:(NSString *)group completion:(void (^)(BOOL ok))completion {
    NSString *bodyStr = [NSString stringWithFormat:@"%@=%@", group ?: @"", target ?: @""];
    [self sendMethod:@"POST" path:@"/groups/select" body:[bodyStr dataUsingEncoding:NSUTF8StringEncoding]
          completion:^(NSInteger code, NSDictionary *json, NSError *error) {
        if (completion) completion(!error && code == 200);
    }];
}

- (void)addCustomRule:(NSString *)ruleLine completion:(void (^)(BOOL ok, NSInteger total, NSString *errorMessage))completion {
    [self sendMethod:@"POST" path:@"/rules/add" body:[ruleLine dataUsingEncoding:NSUTF8StringEncoding]
          completion:^(NSInteger code, NSDictionary *json, NSError *error) {
        BOOL ok = !error && code == 200 && [json[@"ok"] boolValue];
        if (completion) completion(ok, [json[@"total"] integerValue], ok ? nil : (json[@"error"] ?: @"规则格式无效"));
    }];
}

- (void)fetchRulesForGroup:(NSString *)group completion:(void (^)(BOOL ok, NSInteger total, BOOL truncated, NSArray *rules))completion {
    NSString *encoded = [(group ?: @"") stringByAddingPercentEscapesUsingEncoding:NSUTF8StringEncoding] ?: @"";
    NSString *path = [NSString stringWithFormat:@"/rules?group=%@", encoded];
    [self sendMethod:@"GET" path:path body:nil completion:^(NSInteger code, NSDictionary *json, NSError *error) {
        if (error || code != 200 || ![json[@"ok"] boolValue]) {
            if (completion) completion(NO, 0, NO, @[]);
            return;
        }
        NSArray *rules = [json[@"rules"] isKindOfClass:[NSArray class]] ? json[@"rules"] : @[];
        if (completion) completion(YES, [json[@"total"] integerValue], [json[@"truncated"] boolValue], rules);
    }];
}

- (void)deleteRuleLine:(NSString *)ruleLine completion:(void (^)(BOOL ok, NSInteger total, NSString *errorMessage))completion {
    [self sendMethod:@"POST" path:@"/rules/delete" body:[ruleLine dataUsingEncoding:NSUTF8StringEncoding]
          completion:^(NSInteger code, NSDictionary *json, NSError *error) {
        BOOL ok = !error && code == 200 && [json[@"ok"] boolValue];
        if (completion) completion(ok, [json[@"total"] integerValue], ok ? nil : (json[@"error"] ?: @"删除失败"));
    }];
}

- (void)importRulesText:(NSString *)text completion:(void (^)(BOOL ok, NSInteger imported, NSString *errorMessage))completion {
    [self sendMethod:@"POST" path:@"/rules/import" body:[text dataUsingEncoding:NSUTF8StringEncoding]
          completion:^(NSInteger code, NSDictionary *json, NSError *error) {
        BOOL ok = !error && code == 200 && [json[@"ok"] boolValue];
        if (completion) completion(ok, [json[@"imported"] integerValue], ok ? nil : (json[@"error"] ?: @"导入失败"));
    }];
}

@end
