#import "SPQRScanViewController.h"
#import <AVFoundation/AVFoundation.h>
#import <AudioToolbox/AudioToolbox.h>
#import <CoreGraphics/CoreGraphics.h>
#import <CoreMedia/CoreMedia.h>
#import <CoreVideo/CoreVideo.h>
#import <QuartzCore/QuartzCore.h>
#import "../Theme/SPTheme.h"
#import "quirc.h"

@interface SPQRScanViewController () <AVCaptureVideoDataOutputSampleBufferDelegate, UIImagePickerControllerDelegate, UINavigationControllerDelegate>
@property (nonatomic, strong) AVCaptureSession *session;
@property (nonatomic, strong) AVCaptureDevice *captureDevice;
@property (nonatomic, strong) AVCaptureVideoPreviewLayer *previewLayer;
@property (nonatomic, strong) UIView *reticle;
@property (nonatomic, strong) UIView *scanLine;
@property (nonatomic, strong) UILabel *hintLabel;
@property (nonatomic, strong) UIPopoverController *photoPopover;
@property (nonatomic, assign) struct quirc *qr;
@property (nonatomic, assign) BOOL didEmit;
@property (nonatomic, assign) NSInteger frameSkip;
@end

@implementation SPQRScanViewController

- (void)viewDidLoad {
    [super viewDidLoad];
    self.title = @"扫描二维码";
    self.view.backgroundColor = [UIColor blackColor];
    self.qr = quirc_new();

    self.navigationItem.leftBarButtonItem = [[UIBarButtonItem alloc]
        initWithBarButtonSystemItem:UIBarButtonSystemItemCancel
                             target:self
                             action:@selector(closeScanner)];

    self.navigationItem.rightBarButtonItem = [[UIBarButtonItem alloc]
        initWithTitle:@"相册"
                style:UIBarButtonItemStyleBordered
               target:self
               action:@selector(openPhotoLibrary)];

    [self setupCameraPreview];
    [self setupReticleOverlay];

    // Tap anywhere to refocus on older cameras (iPad mini 1 / iPhone 4S/5)
    UITapGestureRecognizer *tap = [[UITapGestureRecognizer alloc] initWithTarget:self action:@selector(handleTapToFocus:)];
    [self.view addGestureRecognizer:tap];
}

- (void)dealloc {
    if (self.qr) {
        quirc_destroy(self.qr);
        self.qr = NULL;
    }
}

- (void)setupCameraPreview {
    AVCaptureDevice *device = [AVCaptureDevice defaultDeviceWithMediaType:AVMediaTypeVideo];
    if (!device) {
        return;
    }
    self.captureDevice = device;

    if ([device lockForConfiguration:nil]) {
        if ([device isFocusModeSupported:AVCaptureFocusModeContinuousAutoFocus]) {
            device.focusMode = AVCaptureFocusModeContinuousAutoFocus;
        }
        if ([device isExposureModeSupported:AVCaptureExposureModeContinuousAutoExposure]) {
            device.exposureMode = AVCaptureExposureModeContinuousAutoExposure;
        }
        if (device.isFocusPointOfInterestSupported) {
            device.focusPointOfInterest = CGPointMake(0.5f, 0.5f);
        }
        [device unlockForConfiguration];
    }

    NSError *error = nil;
    AVCaptureDeviceInput *input = [AVCaptureDeviceInput deviceInputWithDevice:device error:&error];
    if (!input || error) {
        return;
    }

    self.session = [[AVCaptureSession alloc] init];
    // Use high resolution so dense Version 10-14 vless:// Reality QR codes stay sharp!
    if ([self.session canSetSessionPreset:AVCaptureSessionPreset1280x720]) {
        self.session.sessionPreset = AVCaptureSessionPreset1280x720;
    } else if ([self.session canSetSessionPreset:AVCaptureSessionPresetHigh]) {
        self.session.sessionPreset = AVCaptureSessionPresetHigh;
    } else {
        self.session.sessionPreset = AVCaptureSessionPreset640x480;
    }

    if ([self.session canAddInput:input]) {
        [self.session addInput:input];
    }

    AVCaptureVideoDataOutput *output = [[AVCaptureVideoDataOutput alloc] init];
    output.alwaysDiscardsLateVideoFrames = YES;
    output.videoSettings = @{(id)kCVPixelBufferPixelFormatTypeKey: @(kCVPixelFormatType_420YpCbCr8BiPlanarFullRange)};
    dispatch_queue_t queue = dispatch_queue_create("com.skeuoproxy.qr", DISPATCH_QUEUE_SERIAL);
    [output setSampleBufferDelegate:self queue:queue];
    if ([self.session canAddOutput:output]) {
        [self.session addOutput:output];
    }

    self.previewLayer = [AVCaptureVideoPreviewLayer layerWithSession:self.session];
    self.previewLayer.videoGravity = AVLayerVideoGravityResizeAspectFill;
    self.previewLayer.frame = self.view.bounds;
    [self.view.layer addSublayer:self.previewLayer];
}

- (void)setupReticleOverlay {
    self.reticle = [[UIView alloc] initWithFrame:CGRectZero];
    self.reticle.backgroundColor = [UIColor clearColor];
    self.reticle.layer.borderWidth = 2.0f;
    self.reticle.layer.borderColor = [UIColor colorWithRed:0.30f green:0.85f blue:0.40f alpha:0.90f].CGColor;
    self.reticle.layer.cornerRadius = 10.0f;
    self.reticle.userInteractionEnabled = NO;
    [self.view addSubview:self.reticle];

    self.scanLine = [[UIView alloc] initWithFrame:CGRectZero];
    self.scanLine.backgroundColor = [UIColor colorWithRed:0.30f green:0.95f blue:0.42f alpha:0.9f];
    self.scanLine.layer.shadowColor = [UIColor colorWithRed:0.30f green:0.95f blue:0.42f alpha:1.0f].CGColor;
    self.scanLine.layer.shadowRadius = 4.0f;
    self.scanLine.layer.shadowOpacity = 0.9f;
    self.scanLine.layer.shadowOffset = CGSizeZero;
    [self.reticle addSubview:self.scanLine];

    self.hintLabel = [[UILabel alloc] initWithFrame:CGRectZero];
    self.hintLabel.backgroundColor = [UIColor clearColor];
    self.hintLabel.textAlignment = NSTextAlignmentCenter;
    self.hintLabel.numberOfLines = 2;
    self.hintLabel.font = [SPTheme bodyFontOfSize:13.0f];
    self.hintLabel.textColor = [UIColor whiteColor];
    self.hintLabel.text = @"全屏自动识别 · 轻点屏幕可对焦\n也可点右上角「相册」选择二维码图片";
    [SPTheme applyEmbossedDarkText:self.hintLabel];
    [self.view addSubview:self.hintLabel];
}

- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    CGRect b = self.view.bounds;
    self.previewLayer.frame = b;

    // Adaptive large scan frame for both iPhone (320pt) and iPad (768pt)
    CGFloat minSide = MIN(b.size.width, b.size.height);
    CGFloat boxSize = MIN(minSide * 0.68f, 380.0f);
    CGRect boxFrame = CGRectMake((b.size.width - boxSize) * 0.5f,
                                 (b.size.height - boxSize) * 0.5f - 22.0f,
                                 boxSize, boxSize);
    self.reticle.frame = boxFrame;
    self.scanLine.frame = CGRectMake(10.0f, 12.0f, boxSize - 20.0f, 2.0f);
    [self.scanLine.layer removeAnimationForKey:@"scanline"];
    CABasicAnimation *anim = [CABasicAnimation animationWithKeyPath:@"position.y"];
    anim.fromValue = @(12.0f);
    anim.toValue = @(boxSize - 12.0f);
    anim.duration = 2.0;
    anim.autoreverses = YES;
    anim.repeatCount = HUGE_VALF;
    [self.scanLine.layer addAnimation:anim forKey:@"scanline"];

    self.hintLabel.frame = CGRectMake(16.0f, CGRectGetMaxY(boxFrame) + 16.0f, b.size.width - 32.0f, 40.0f);
}

- (void)handleTapToFocus:(UITapGestureRecognizer *)gr {
    if (!self.captureDevice || !self.previewLayer) return;
    CGPoint pt = [gr locationInView:self.view];
    CGPoint interest = [self.previewLayer captureDevicePointOfInterestForPoint:pt];
    if ([self.captureDevice lockForConfiguration:nil]) {
        if (self.captureDevice.isFocusPointOfInterestSupported) {
            self.captureDevice.focusPointOfInterest = interest;
        }
        if ([self.captureDevice isFocusModeSupported:AVCaptureFocusModeAutoFocus]) {
            self.captureDevice.focusMode = AVCaptureFocusModeAutoFocus;
        }
        if (self.captureDevice.isExposurePointOfInterestSupported) {
            self.captureDevice.exposurePointOfInterest = interest;
        }
        if ([self.captureDevice isExposureModeSupported:AVCaptureExposureModeAutoExpose]) {
            self.captureDevice.exposureMode = AVCaptureExposureModeAutoExpose;
        }
        [self.captureDevice unlockForConfiguration];
    }
}

- (void)viewDidAppear:(BOOL)animated {
    [super viewDidAppear:animated];
    [self.session startRunning];
}

- (void)viewWillDisappear:(BOOL)animated {
    [super viewWillDisappear:animated];
    [self.session stopRunning];
}

#pragma mark - Photo Library Import

- (void)openPhotoLibrary {
    if (![UIImagePickerController isSourceTypeAvailable:UIImagePickerControllerSourceTypePhotoLibrary]) {
        return;
    }
    UIImagePickerController *picker = [[UIImagePickerController alloc] init];
    picker.sourceType = UIImagePickerControllerSourceTypePhotoLibrary;
    picker.delegate = self;
    if (UI_USER_INTERFACE_IDIOM() == UIUserInterfaceIdiomPad) {
        self.photoPopover = [[UIPopoverController alloc] initWithContentViewController:picker];
        [self.photoPopover presentPopoverFromBarButtonItem:self.navigationItem.rightBarButtonItem
                                  permittedArrowDirections:UIPopoverArrowDirectionAny
                                                  animated:YES];
    } else {
        [self presentViewController:picker animated:YES completion:nil];
    }
}

- (void)imagePickerController:(UIImagePickerController *)picker didFinishPickingMediaWithInfo:(NSDictionary *)info {
    UIImage *image = info[UIImagePickerControllerOriginalImage];
    void (^processImage)(void) = ^{
        if (!image) return;
        NSString *decoded = [self decodeQRFromUIImage:image];
        if (decoded.length > 0) {
            [self emitDecodedURI:decoded];
        } else {
            UIAlertView *a = [[UIAlertView alloc] initWithTitle:@"未识别到二维码"
                                                        message:@"请确保图片清晰、无强烈反光或遮挡。"
                                                       delegate:nil
                                              cancelButtonTitle:@"好"
                                              otherButtonTitles:nil];
            [a show];
        }
    };

    if (self.photoPopover) {
        [self.photoPopover dismissPopoverAnimated:YES];
        self.photoPopover = nil;
        dispatch_async(dispatch_get_main_queue(), processImage);
    } else {
        [picker dismissViewControllerAnimated:YES completion:processImage];
    }
}

- (void)imagePickerControllerDidCancel:(UIImagePickerController *)picker {
    if (self.photoPopover) {
        [self.photoPopover dismissPopoverAnimated:YES];
        self.photoPopover = nil;
    } else {
        [picker dismissViewControllerAnimated:YES completion:nil];
    }
}

- (NSString *)decodeQRFromUIImage:(UIImage *)image {
    // Try two scales (max 1200px, then max 720px) for reliable decode on 512MB RAM devices.
    NSArray *maxDims = @[@1200, @720];
    for (NSNumber *maxNum in maxDims) {
        NSString *res = [self decodeQRFromUIImage:image maxDimension:[maxNum floatValue]];
        if (res.length > 0) return res;
    }
    return nil;
}

- (NSString *)decodeQRFromUIImage:(UIImage *)image maxDimension:(CGFloat)maxDim {
    CGImageRef cg = image.CGImage;
    if (!cg) return nil;
    CGFloat srcW = CGImageGetWidth(cg);
    CGFloat srcH = CGImageGetHeight(cg);
    if (srcW <= 0 || srcH <= 0) return nil;

    CGFloat scale = 1.0f;
    CGFloat longest = MAX(srcW, srcH);
    if (longest > maxDim) {
        scale = maxDim / longest;
    }
    int w = MAX(1, (int)roundf(srcW * scale));
    int h = MAX(1, (int)roundf(srcH * scale));

    struct quirc *q = quirc_new();
    if (!q || quirc_resize(q, w, h) != 0) {
        if (q) quirc_destroy(q);
        return nil;
    }

    int qw = 0, qh = 0;
    uint8_t *dst = quirc_begin(q, &qw, &qh);
    CGColorSpaceRef gray = CGColorSpaceCreateDeviceGray();
    CGContextRef ctx = CGBitmapContextCreate(dst, (size_t)qw, (size_t)qh, 8, (size_t)qw, gray, kCGImageAlphaNone);
    CGContextSetFillColorWithColor(ctx, [UIColor whiteColor].CGColor);
    CGContextFillRect(ctx, CGRectMake(0, 0, qw, qh));
    CGContextDrawImage(ctx, CGRectMake(0, 0, qw, qh), cg);
    CGContextRelease(ctx);
    CGColorSpaceRelease(gray);
    quirc_end(q);

    NSString *found = nil;
    int count = quirc_count(q);
    for (int i = 0; i < count; i++) {
        struct quirc_code code;
        struct quirc_data data;
        quirc_extract(q, i, &code);
        if (quirc_decode(&code, &data) == QUIRC_SUCCESS && data.payload_len > 0) {
            found = [[NSString alloc] initWithBytes:data.payload
                                             length:(NSUInteger)data.payload_len
                                           encoding:NSUTF8StringEncoding];
            if (found.length > 0) break;
        }
    }
    quirc_destroy(q);
    return found;
}

#pragma mark - Live Camera Delegate

- (void)captureOutput:(AVCaptureOutput *)captureOutput
didOutputSampleBuffer:(CMSampleBufferRef)sampleBuffer
       fromConnection:(AVCaptureConnection *)connection {
    if (self.didEmit || !self.qr) return;

    self.frameSkip = (self.frameSkip + 1) % 2;
    if (self.frameSkip != 0) return;

    CVImageBufferRef imgBuf = CMSampleBufferGetImageBuffer(sampleBuffer);
    if (!imgBuf) return;

    CVPixelBufferLockBaseAddress(imgBuf, kCVPixelBufferLock_ReadOnly);
    size_t width = CVPixelBufferGetWidthOfPlane(imgBuf, 0);
    size_t height = CVPixelBufferGetHeightOfPlane(imgBuf, 0);
    size_t stride = CVPixelBufferGetBytesPerRowOfPlane(imgBuf, 0);
    uint8_t *base = (uint8_t *)CVPixelBufferGetBaseAddressOfPlane(imgBuf, 0);

    if (base && width > 0 && height > 0) {
        if (quirc_resize(self.qr, (int)width, (int)height) == 0) {
            int qw = 0, qh = 0;
            uint8_t *dst = quirc_begin(self.qr, &qw, &qh);
            for (int y = 0; y < qh; y++) {
                memcpy(dst + y * qw, base + y * stride, (size_t)qw);
            }
            quirc_end(self.qr);

            int count = quirc_count(self.qr);
            for (int i = 0; i < count; i++) {
                struct quirc_code code;
                struct quirc_data data;
                quirc_extract(self.qr, i, &code);
                if (quirc_decode(&code, &data) == QUIRC_SUCCESS && data.payload_len > 0) {
                    NSString *uri = [[NSString alloc] initWithBytes:data.payload
                                                             length:(NSUInteger)data.payload_len
                                                           encoding:NSUTF8StringEncoding];
                    if (uri.length > 0) {
                        [self emitDecodedURI:uri];
                        break;
                    }
                }
            }
        }
    }

    CVPixelBufferUnlockBaseAddress(imgBuf, kCVPixelBufferLock_ReadOnly);
}

- (void)emitDecodedURI:(NSString *)uri {
    if (self.didEmit) return;
    self.didEmit = YES;
    dispatch_async(dispatch_get_main_queue(), ^{
        AudioServicesPlaySystemSound(1057);
        [self.session stopRunning];
        id<SPQRScanDelegate> del = self.delegate;
        [self dismissViewControllerAnimated:YES completion:^{
            if ([del respondsToSelector:@selector(qrScannerDidDecodeURI:)]) {
                [del qrScannerDidDecodeURI:uri];
            }
        }];
    });
}

- (void)closeScanner {
    [self dismissViewControllerAnimated:YES completion:nil];
}

@end
