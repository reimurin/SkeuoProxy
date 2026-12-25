#import "SPNode.h"

@implementation SPNode

- (NSString *)protocolBadgeTitle {
    switch (self.protocol) {
        case SPProtocolVLESS: return @"VLESS";
        case SPProtocolReality: return @"REALITY";
        case SPProtocolShadowsocks: return @"SS";
        case SPProtocolShadowsocksR: return @"SSR";
    }
    return @"NODE";
}

- (NSString *)summaryLine {
    NSString *hostStr = self.host ?: @"";
    return [NSString stringWithFormat:@"%@:%ld", hostStr, (long)self.port];
}

- (NSDictionary *)toDictionary {
    NSMutableDictionary *dict = [NSMutableDictionary dictionary];
    dict[@"id"] = self.nodeId ?: @"";
    dict[@"name"] = self.name ?: @"";
    dict[@"protocol"] = [self protocolBadgeTitle].lowercaseString;
    dict[@"host"] = self.host ?: @"";
    dict[@"port"] = @(self.port);
    if (self.uuid) dict[@"uuid"] = self.uuid;
    if (self.flow) dict[@"flow"] = self.flow;
    if (self.security) dict[@"security"] = self.security;
    if (self.sni) dict[@"sni"] = self.sni;
    if (self.fingerprint) dict[@"fingerprint"] = self.fingerprint;
    if (self.publicKey) dict[@"public_key"] = self.publicKey;
    if (self.shortId) dict[@"short_id"] = self.shortId;
    if (self.network) dict[@"network"] = self.network;
    if (self.method) dict[@"method"] = self.method;
    if (self.password) dict[@"password"] = self.password;
    if (self.ssrProtocol) dict[@"ssr_protocol"] = self.ssrProtocol;
    if (self.ssrProtocolParam) dict[@"ssr_protocol_param"] = self.ssrProtocolParam;
    if (self.ssrObfs) dict[@"ssr_obfs"] = self.ssrObfs;
    if (self.ssrObfsParam) dict[@"ssr_obfs_param"] = self.ssrObfsParam;
    return dict;
}

@end
