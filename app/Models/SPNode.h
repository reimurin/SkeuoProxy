#import <UIKit/UIKit.h>

typedef NS_ENUM(NSInteger, SPProtocolType) {
    SPProtocolVLESS = 0,
    SPProtocolReality = 1,
    SPProtocolShadowsocks = 2,
    SPProtocolShadowsocksR = 3
};

@interface SPNode : NSObject

@property (nonatomic, copy) NSString *nodeId;
@property (nonatomic, copy) NSString *name;
@property (nonatomic, assign) SPProtocolType protocol;
@property (nonatomic, copy) NSString *host;
@property (nonatomic, assign) NSInteger port;

// VLESS / Reality
@property (nonatomic, copy) NSString *uuid;
@property (nonatomic, copy) NSString *flow;
@property (nonatomic, copy) NSString *security;
@property (nonatomic, copy) NSString *sni;
@property (nonatomic, copy) NSString *fingerprint;
@property (nonatomic, copy) NSString *publicKey;
@property (nonatomic, copy) NSString *shortId;
@property (nonatomic, copy) NSString *network;

// Shadowsocks / ShadowsocksR
@property (nonatomic, copy) NSString *method;
@property (nonatomic, copy) NSString *password;
@property (nonatomic, copy) NSString *ssrProtocol;
@property (nonatomic, copy) NSString *ssrProtocolParam;
@property (nonatomic, copy) NSString *ssrObfs;
@property (nonatomic, copy) NSString *ssrObfsParam;

// Runtime display metadata
@property (nonatomic, assign) NSInteger latencyMs;

- (NSString *)protocolBadgeTitle;
- (NSString *)summaryLine;
- (NSDictionary *)toDictionary;

@end
