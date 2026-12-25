#import <UIKit/UIKit.h>

@protocol SPQRScanDelegate <NSObject>
@optional
- (void)qrScannerDidDecodeURI:(NSString *)uri;
@end

@interface SPQRScanViewController : UIViewController
@property (nonatomic, weak) id<SPQRScanDelegate> delegate;
@end
