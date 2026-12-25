#import <Foundation/Foundation.h>
#import "SPNode.h"

@interface SPNodeStore : NSObject

+ (instancetype)sharedStore;

@property (nonatomic, readonly) NSArray *nodes;
@property (nonatomic, copy) NSString *activeNodeId;

- (SPNode *)activeNode;
- (void)addOrUpdateNode:(SPNode *)node;
- (void)removeNodeAtIndex:(NSUInteger)index;
- (void)save;
- (void)reload;

+ (SPNode *)nodeFromDictionary:(NSDictionary *)dict;

@end
