#import <UIKit/UIKit.h>
#import "../Models/SPNode.h"

typedef NS_ENUM(NSInteger, SPConnectionState) {
    SPConnectionStateIdle = 0,
    SPConnectionStateConnecting = 1,
    SPConnectionStateConnected = 2,
    SPConnectionStateError = 3
};

@interface SPTheme : NSObject

+ (void)applyGlobalAppearance;

// Authentic iOS 6 skeuomorphic palette
+ (UIColor *)pinstripeBackgroundColor;
+ (UIColor *)darkLinenBackgroundColor;
+ (UIColor *)navBarTintColor;
+ (UIColor *)cardSurfaceColor;
+ (UIColor *)cardBorderColor;
+ (UIColor *)primaryTextColor;
+ (UIColor *)secondaryTextColor;
+ (UIColor *)ledColorForState:(SPConnectionState)state;
+ (UIColor *)badgeColorForProtocol:(SPProtocolType)protocol;

// Typography (native Helvetica Neue)
+ (UIFont *)titleFontOfSize:(CGFloat)size;
+ (UIFont *)bodyFontOfSize:(CGFloat)size;
+ (UIFont *)monoFontOfSize:(CGFloat)size;

// Tactile helpers
+ (void)styleSkeuomorphicCard:(UIView *)view;
+ (UIView *)protocolBadgeForType:(SPProtocolType)protocol title:(NSString *)title;
+ (void)applyEmbossedLightText:(UILabel *)label;
+ (void)applyEmbossedDarkText:(UILabel *)label;

@end
