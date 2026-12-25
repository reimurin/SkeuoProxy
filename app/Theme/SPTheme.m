#import "SPTheme.h"
#import <QuartzCore/QuartzCore.h>

@implementation SPTheme

+ (void)applyGlobalAppearance {
    // Classic glossy steel-blue iOS 6 navigation bar
    UIImage *navBg = [UIImage imageNamed:@"nav_bar_bg.png"];
    if (navBg) {
        [[UINavigationBar appearance] setBackgroundImage:navBg forBarMetrics:UIBarMetricsDefault];
    } else {
        [[UINavigationBar appearance] setTintColor:[self navBarTintColor]];
    }
    NSDictionary *navTitleAttrs = @{
        UITextAttributeFont: [self titleFontOfSize:19.0f],
        UITextAttributeTextColor: [UIColor whiteColor],
        UITextAttributeTextShadowColor: [UIColor colorWithWhite:0.0f alpha:0.65f],
        UITextAttributeTextShadowOffset: [NSValue valueWithUIOffset:UIOffsetMake(0, -1)]
    };
    [[UINavigationBar appearance] setTitleTextAttributes:navTitleAttrs];

    // Classic dark brushed tab bar
    [[UITabBar appearance] setTintColor:[UIColor colorWithRed:0.12f green:0.13f blue:0.15f alpha:1.0f]];
    [[UITabBar appearance] setSelectedImageTintColor:[UIColor colorWithRed:0.28f green:0.68f blue:1.0f alpha:1.0f]];
}

+ (UIColor *)pinstripeBackgroundColor {
    static UIColor *pattern = nil;
    if (!pattern) {
        CGSize size = CGSizeMake(8.0f, 8.0f);
        UIGraphicsBeginImageContextWithOptions(size, YES, 0.0f);
        CGContextRef ctx = UIGraphicsGetCurrentContext();
        CGContextSetFillColorWithColor(ctx, [UIColor colorWithRed:0.796f green:0.824f blue:0.847f alpha:1.0f].CGColor);
        CGContextFillRect(ctx, CGRectMake(0, 0, size.width, size.height));
        CGContextSetFillColorWithColor(ctx, [UIColor colorWithRed:0.839f green:0.863f blue:0.882f alpha:1.0f].CGColor);
        CGContextFillRect(ctx, CGRectMake(0, 0, 2.0f, size.height));
        CGContextFillRect(ctx, CGRectMake(4.0f, 0, 2.0f, size.height));
        UIImage *tile = UIGraphicsGetImageFromCurrentImageContext();
        UIGraphicsEndImageContext();
        pattern = [UIColor colorWithPatternImage:tile];
    }
    return pattern;
}

+ (UIColor *)darkLinenBackgroundColor {
    static UIColor *linen = nil;
    if (!linen) {
        CGSize size = CGSizeMake(12.0f, 12.0f);
        UIGraphicsBeginImageContextWithOptions(size, YES, 0.0f);
        CGContextRef ctx = UIGraphicsGetCurrentContext();
        CGContextSetFillColorWithColor(ctx, [UIColor colorWithRed:0.168f green:0.188f blue:0.212f alpha:1.0f].CGColor);
        CGContextFillRect(ctx, CGRectMake(0, 0, size.width, size.height));
        CGContextSetFillColorWithColor(ctx, [UIColor colorWithWhite:1.0f alpha:0.035f].CGColor);
        for (CGFloat i = 0; i < size.width; i += 3.0f) {
            CGContextFillRect(ctx, CGRectMake(i, 0, 1.0f, size.height));
            CGContextFillRect(ctx, CGRectMake(0, i, size.width, 1.0f));
        }
        UIImage *tile = UIGraphicsGetImageFromCurrentImageContext();
        UIGraphicsEndImageContext();
        linen = [UIColor colorWithPatternImage:tile];
    }
    return linen;
}

+ (UIColor *)navBarTintColor {
    return [UIColor colorWithRed:0.282f green:0.376f blue:0.494f alpha:1.0f];
}

+ (UIColor *)cardSurfaceColor {
    return [UIColor colorWithRed:0.969f green:0.973f blue:0.980f alpha:1.0f];
}

+ (UIColor *)cardBorderColor {
    return [UIColor colorWithRed:0.671f green:0.682f blue:0.702f alpha:1.0f];
}

+ (UIColor *)primaryTextColor {
    return [UIColor colorWithRed:0.122f green:0.141f blue:0.169f alpha:1.0f];
}

+ (UIColor *)secondaryTextColor {
    return [UIColor colorWithRed:0.357f green:0.400f blue:0.451f alpha:1.0f];
}

+ (UIColor *)ledColorForState:(SPConnectionState)state {
    switch (state) {
        case SPConnectionStateConnected:
            return [UIColor colorWithRed:0.298f green:0.851f blue:0.392f alpha:1.0f];
        case SPConnectionStateConnecting:
            return [UIColor colorWithRed:0.961f green:0.651f blue:0.137f alpha:1.0f];
        case SPConnectionStateError:
            return [UIColor colorWithRed:0.851f green:0.231f blue:0.188f alpha:1.0f];
        case SPConnectionStateIdle:
        default:
            return [UIColor colorWithRed:0.541f green:0.573f blue:0.604f alpha:1.0f];
    }
}

+ (UIColor *)badgeColorForProtocol:(SPProtocolType)protocol {
    switch (protocol) {
        case SPProtocolVLESS:
            return [UIColor colorWithRed:0.231f green:0.435f blue:0.627f alpha:1.0f];
        case SPProtocolReality:
            return [UIColor colorWithRed:0.180f green:0.522f blue:0.333f alpha:1.0f];
        case SPProtocolShadowsocks:
            return [UIColor colorWithRed:0.392f green:0.353f blue:0.557f alpha:1.0f];
        case SPProtocolShadowsocksR:
            return [UIColor colorWithRed:0.710f green:0.396f blue:0.165f alpha:1.0f];
    }
    return [UIColor darkGrayColor];
}

+ (UIFont *)titleFontOfSize:(CGFloat)size {
    return [UIFont fontWithName:@"HelveticaNeue-Bold" size:size] ?: [UIFont boldSystemFontOfSize:size];
}

+ (UIFont *)bodyFontOfSize:(CGFloat)size {
    return [UIFont fontWithName:@"HelveticaNeue" size:size] ?: [UIFont systemFontOfSize:size];
}

+ (UIFont *)monoFontOfSize:(CGFloat)size {
    return [UIFont fontWithName:@"CourierNewPS-BoldMT" size:size] ?: [UIFont systemFontOfSize:size];
}

+ (void)styleSkeuomorphicCard:(UIView *)view {
    view.backgroundColor = [self cardSurfaceColor];
    view.layer.cornerRadius = 9.0f;
    view.layer.borderWidth = 1.0f;
    view.layer.borderColor = [self cardBorderColor].CGColor;
    view.layer.shadowColor = [UIColor blackColor].CGColor;
    view.layer.shadowOpacity = 0.16f;
    view.layer.shadowRadius = 2.0f;
    view.layer.shadowOffset = CGSizeMake(0.0f, 1.0f);
    view.layer.shouldRasterize = YES;
    view.layer.rasterizationScale = [[UIScreen mainScreen] scale];
}

+ (UIView *)protocolBadgeForType:(SPProtocolType)protocol title:(NSString *)title {
    UILabel *badge = [[UILabel alloc] initWithFrame:CGRectMake(0, 0, 62.0f, 22.0f)];
    badge.text = title;
    badge.textAlignment = NSTextAlignmentCenter;
    badge.font = [self titleFontOfSize:10.0f];
    badge.textColor = [UIColor whiteColor];
    badge.backgroundColor = [self badgeColorForProtocol:protocol];
    badge.layer.cornerRadius = 4.0f;
    badge.layer.masksToBounds = YES;
    badge.layer.borderWidth = 1.0f;
    badge.layer.borderColor = [UIColor colorWithWhite:0.0f alpha:0.25f].CGColor;
    [self applyEmbossedDarkText:badge];
    return badge;
}

+ (void)applyEmbossedLightText:(UILabel *)label {
    label.shadowColor = [UIColor colorWithWhite:1.0f alpha:0.8f];
    label.shadowOffset = CGSizeMake(0.0f, 1.0f);
}

+ (void)applyEmbossedDarkText:(UILabel *)label {
    label.shadowColor = [UIColor colorWithWhite:0.0f alpha:0.55f];
    label.shadowOffset = CGSizeMake(0.0f, -1.0f);
}

@end
