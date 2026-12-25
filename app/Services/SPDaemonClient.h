#import <Foundation/Foundation.h>
#import "../Models/SPNode.h"

@interface SPDaemonClient : NSObject

+ (instancetype)sharedClient;

- (void)startWithNode:(SPNode *)node completion:(void (^)(BOOL ok, NSString *errorMessage))completion;
- (void)stopWithCompletion:(void (^)(BOOL ok))completion;
- (void)syncNodes:(NSArray *)nodes completion:(void (^)(BOOL ok))completion;
- (void)parseURI:(NSString *)uri completion:(void (^)(SPNode *node, NSString *errorMessage))completion;
- (void)pingNode:(SPNode *)node completion:(void (^)(BOOL ok, NSInteger rttMs, NSString *errorMessage))completion;
- (void)pingProxyURL:(NSString *)url completion:(void (^)(BOOL ok, NSInteger rttMs, NSInteger statusCode, NSString *errorMessage))completion;
- (void)setSystemProxyEnabled:(BOOL)enabled completion:(void (^)(BOOL ok, NSString *errorMessage))completion;
- (void)fetchStatusWithCompletion:(void (^)(BOOL alive, BOOL running, BOOL sysProxy, NSInteger rulesCount, unsigned long long rxBytes, unsigned long long txBytes))completion;
- (void)fetchGroupsWithCompletion:(void (^)(BOOL ok, NSInteger totalRules, NSArray *groups))completion;
- (void)selectTarget:(NSString *)target forGroup:(NSString *)group completion:(void (^)(BOOL ok))completion;
- (void)addCustomRule:(NSString *)ruleLine completion:(void (^)(BOOL ok, NSInteger total, NSString *errorMessage))completion;
- (void)fetchRulesForGroup:(NSString *)group completion:(void (^)(BOOL ok, NSInteger total, BOOL truncated, NSArray *rules))completion;
- (void)deleteRuleLine:(NSString *)ruleLine completion:(void (^)(BOOL ok, NSInteger total, NSString *errorMessage))completion;
- (void)importRulesText:(NSString *)text completion:(void (^)(BOOL ok, NSInteger imported, NSString *errorMessage))completion;

@end
