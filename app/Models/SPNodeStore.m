#import "SPNodeStore.h"

@interface SPNodeStore ()
@property (nonatomic, strong) NSMutableArray *mutableNodes;
@end

@implementation SPNodeStore

+ (instancetype)sharedStore {
    static SPNodeStore *instance = nil;
    static dispatch_once_t onceToken;
    dispatch_once(&onceToken, ^{
        instance = [[SPNodeStore alloc] init];
    });
    return instance;
}

- (instancetype)init {
    self = [super init];
    if (self) {
        _mutableNodes = [NSMutableArray array];
        [self reload];
    }
    return self;
}

- (NSString *)storePath {
    NSString *dir = @"/var/mobile/Library/Preferences";
    NSFileManager *fm = [NSFileManager defaultManager];
    if (![fm fileExistsAtPath:dir]) {
        [fm createDirectoryAtPath:dir withIntermediateDirectories:YES attributes:nil error:nil];
    }
    return [dir stringByAppendingPathComponent:@"com.skeuoproxy.nodes.json"];
}

- (NSArray *)nodes {
    return [self.mutableNodes copy];
}

- (SPNode *)activeNode {
    if (!self.activeNodeId.length) {
        return self.mutableNodes.firstObject;
    }
    for (SPNode *n in self.mutableNodes) {
        if ([n.nodeId isEqualToString:self.activeNodeId]) {
            return n;
        }
    }
    return self.mutableNodes.firstObject;
}

- (void)addOrUpdateNode:(SPNode *)node {
    if (!node) return;
    if (!node.nodeId.length) {
        node.nodeId = [[NSUUID UUID] UUIDString];
    }
    NSInteger existingIdx = NSNotFound;
    for (NSUInteger i = 0; i < self.mutableNodes.count; i++) {
        SPNode *n = self.mutableNodes[i];
        if ([n.nodeId isEqualToString:node.nodeId]) {
            existingIdx = (NSInteger)i;
            break;
        }
    }
    if (existingIdx != NSNotFound) {
        self.mutableNodes[(NSUInteger)existingIdx] = node;
    } else {
        [self.mutableNodes addObject:node];
    }
    if (!self.activeNodeId.length) {
        self.activeNodeId = node.nodeId;
    }
    [self save];
}

- (void)removeNodeAtIndex:(NSUInteger)index {
    if (index >= self.mutableNodes.count) return;
    SPNode *removed = self.mutableNodes[index];
    [self.mutableNodes removeObjectAtIndex:index];
    if ([removed.nodeId isEqualToString:self.activeNodeId]) {
        self.activeNodeId = [(SPNode *)self.mutableNodes.firstObject nodeId];
    }
    [self save];
}

- (void)save {
    NSMutableArray *arr = [NSMutableArray arrayWithCapacity:self.mutableNodes.count];
    for (SPNode *n in self.mutableNodes) {
        [arr addObject:[n toDictionary]];
    }
    NSDictionary *root = @{
        @"active_id": self.activeNodeId ?: @"",
        @"nodes": arr
    };
    NSData *data = [NSJSONSerialization dataWithJSONObject:root options:NSJSONWritingPrettyPrinted error:nil];
    if (data) {
        [data writeToFile:[self storePath] atomically:YES];
    }
}

- (void)reload {
    [self.mutableNodes removeAllObjects];
    NSData *data = [NSData dataWithContentsOfFile:[self storePath]];
    if (!data) return;
    id obj = [NSJSONSerialization JSONObjectWithData:data options:0 error:nil];
    if (![obj isKindOfClass:[NSDictionary class]]) return;
    NSDictionary *root = (NSDictionary *)obj;
    self.activeNodeId = root[@"active_id"];
    NSArray *arr = root[@"nodes"];
    if ([arr isKindOfClass:[NSArray class]]) {
        for (NSDictionary *d in arr) {
            if ([d isKindOfClass:[NSDictionary class]]) {
                [self.mutableNodes addObject:[SPNodeStore nodeFromDictionary:d]];
            }
        }
    }
}

+ (SPNode *)nodeFromDictionary:(NSDictionary *)dict {
    SPNode *n = [[SPNode alloc] init];
    n.nodeId = dict[@"id"] ?: [[NSUUID UUID] UUIDString];
    n.name = dict[@"name"] ?: @"未命名节点";
    NSString *proto = [dict[@"protocol"] lowercaseString] ?: @"vless";
    if ([proto isEqualToString:@"reality"]) {
        n.protocol = SPProtocolReality;
    } else if ([proto isEqualToString:@"shadowsocks"] || [proto isEqualToString:@"ss"]) {
        n.protocol = SPProtocolShadowsocks;
    } else if ([proto isEqualToString:@"ssr"] || [proto isEqualToString:@"shadowsocksr"]) {
        n.protocol = SPProtocolShadowsocksR;
    } else {
        n.protocol = SPProtocolVLESS;
    }
    n.host = dict[@"host"] ?: @"";
    n.port = [dict[@"port"] integerValue];
    n.uuid = dict[@"uuid"];
    n.flow = dict[@"flow"];
    n.security = dict[@"security"];
    n.sni = dict[@"sni"];
    n.fingerprint = dict[@"fingerprint"] ?: dict[@"fp"];
    n.publicKey = dict[@"public_key"] ?: dict[@"pbk"];
    n.shortId = dict[@"short_id"] ?: dict[@"sid"];
    n.network = dict[@"network"];
    n.method = dict[@"method"];
    n.password = dict[@"password"];
    n.ssrProtocol = dict[@"ssr_protocol"];
    n.ssrProtocolParam = dict[@"ssr_protocol_param"];
    n.ssrObfs = dict[@"ssr_obfs"];
    n.ssrObfsParam = dict[@"ssr_obfs_param"];
    return n;
}

@end
