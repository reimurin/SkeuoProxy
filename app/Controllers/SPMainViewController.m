#import "SPMainViewController.h"
#import <QuartzCore/QuartzCore.h>
#import "../Theme/SPTheme.h"
#import "../Models/SPNode.h"
#import "../Models/SPNodeStore.h"
#import "../Services/SPDaemonClient.h"
#import "SPQRScanViewController.h"

@interface SPMainViewController () <SPQRScanDelegate>
@property (nonatomic, assign) SPConnectionState connState;
@property (nonatomic, strong) UIView *deckView;
@property (nonatomic, strong) UIView *bezelView;
@property (nonatomic, strong) UIView *ledDot;
@property (nonatomic, strong) UILabel *statusLabel;
@property (nonatomic, strong) UILabel *metricsLabel;
@property (nonatomic, strong) UIButton *powerButton;
@property (nonatomic, strong) UIView *nodeCard;
@property (nonatomic, strong) UIView *badgeContainer;
@property (nonatomic, strong) UILabel *nodeNameLabel;
@property (nonatomic, strong) UILabel *nodeAddrLabel;
@property (nonatomic, strong) UIButton *scanBtn;
@property (nonatomic, strong) UIButton *pingBtn;
@property (nonatomic, strong) NSTimer *pollTimer;
@property (nonatomic, assign) NSInteger lastRttMs;
@end

@implementation SPMainViewController

- (instancetype)init {
    self = [super init];
    if (self) {
        self.title = @"SkeuoProxy";
        self.connState = SPConnectionStateIdle;
        self.lastRttMs = -1;
    }
    return self;
}

- (void)viewDidLoad {
    [super viewDidLoad];
    self.view.backgroundColor = [SPTheme pinstripeBackgroundColor];
    self.view.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;

    self.deckView = [[UIView alloc] initWithFrame:CGRectZero];
    self.deckView.backgroundColor = [SPTheme darkLinenBackgroundColor];
    [self.view addSubview:self.deckView];

    self.bezelView = [[UIView alloc] initWithFrame:CGRectZero];
    self.bezelView.backgroundColor = [UIColor colorWithWhite:1.0f alpha:0.65f];
    [self.view addSubview:self.bezelView];

    self.ledDot = [[UIView alloc] initWithFrame:CGRectMake(0, 0, 12.0f, 12.0f)];
    self.ledDot.layer.cornerRadius = 6.0f;
    self.ledDot.layer.borderWidth = 1.0f;
    self.ledDot.layer.borderColor = [UIColor colorWithWhite:0.0f alpha:0.45f].CGColor;
    [self.deckView addSubview:self.ledDot];

    self.statusLabel = [[UILabel alloc] initWithFrame:CGRectZero];
    self.statusLabel.backgroundColor = [UIColor clearColor];
    self.statusLabel.font = [SPTheme titleFontOfSize:16.0f];
    self.statusLabel.textColor = [UIColor whiteColor];
    [SPTheme applyEmbossedDarkText:self.statusLabel];
    [self.deckView addSubview:self.statusLabel];

    self.metricsLabel = [[UILabel alloc] initWithFrame:CGRectZero];
    self.metricsLabel.backgroundColor = [UIColor clearColor];
    self.metricsLabel.font = [SPTheme monoFontOfSize:11.0f];
    self.metricsLabel.textColor = [UIColor colorWithWhite:0.80f alpha:1.0f];
    self.metricsLabel.textAlignment = NSTextAlignmentCenter;
    self.metricsLabel.text = @"RTT: -- ms   RX: 0 KB   TX: 0 KB";
    [self.deckView addSubview:self.metricsLabel];

    self.powerButton = [UIButton buttonWithType:UIButtonTypeCustom];
    UIImage *idleImg = [UIImage imageNamed:@"btn_power_idle.png"];
    UIImage *pressedImg = [UIImage imageNamed:@"btn_power_pressed.png"];
    if (idleImg) {
        [self.powerButton setBackgroundImage:idleImg forState:UIControlStateNormal];
        [self.powerButton setBackgroundImage:(pressedImg ?: idleImg) forState:UIControlStateHighlighted];
    }
    self.powerButton.accessibilityLabel = @"切换代理连接";
    [self.powerButton addTarget:self action:@selector(toggleConnection) forControlEvents:UIControlEventTouchUpInside];
    [self.deckView addSubview:self.powerButton];

    self.nodeCard = [[UIView alloc] initWithFrame:CGRectZero];
    [SPTheme styleSkeuomorphicCard:self.nodeCard];
    [self.view addSubview:self.nodeCard];

    self.badgeContainer = [[UIView alloc] initWithFrame:CGRectMake(14.0f, 15.0f, 62.0f, 22.0f)];
    [self.nodeCard addSubview:self.badgeContainer];

    self.nodeNameLabel = [[UILabel alloc] initWithFrame:CGRectZero];
    self.nodeNameLabel.backgroundColor = [UIColor clearColor];
    self.nodeNameLabel.font = [SPTheme titleFontOfSize:15.0f];
    self.nodeNameLabel.textColor = [SPTheme primaryTextColor];
    self.nodeNameLabel.lineBreakMode = NSLineBreakByTruncatingTail;
    [SPTheme applyEmbossedLightText:self.nodeNameLabel];
    [self.nodeCard addSubview:self.nodeNameLabel];

    self.nodeAddrLabel = [[UILabel alloc] initWithFrame:CGRectZero];
    self.nodeAddrLabel.backgroundColor = [UIColor clearColor];
    self.nodeAddrLabel.font = [SPTheme bodyFontOfSize:12.0f];
    self.nodeAddrLabel.textColor = [SPTheme secondaryTextColor];
    self.nodeAddrLabel.lineBreakMode = NSLineBreakByTruncatingMiddle;
    [self.nodeCard addSubview:self.nodeAddrLabel];

    self.scanBtn = [UIButton buttonWithType:UIButtonTypeRoundedRect];
    self.scanBtn.titleLabel.font = [SPTheme titleFontOfSize:14.0f];
    [self.scanBtn setTitle:@"扫码 / 相册导入" forState:UIControlStateNormal];
    [self.scanBtn addTarget:self action:@selector(openQRScanner) forControlEvents:UIControlEventTouchUpInside];
    [self.view addSubview:self.scanBtn];

    self.pingBtn = [UIButton buttonWithType:UIButtonTypeRoundedRect];
    self.pingBtn.titleLabel.font = [SPTheme titleFontOfSize:14.0f];
    [self.pingBtn setTitle:@"测试延迟" forState:UIControlStateNormal];
    [self.pingBtn addTarget:self action:@selector(pingActiveNode) forControlEvents:UIControlEventTouchUpInside];
    [self.view addSubview:self.pingBtn];

    [self updateActiveNodeCard];
    [self updateVisualState];
}

- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    CGFloat w = self.view.bounds.size.width;
    BOOL isPad = (UI_USER_INTERFACE_IDIOM() == UIUserInterfaceIdiomPad);

    // Centered responsive column: full width on iPhone, balanced 460pt column on iPad
    CGFloat colW = isPad ? MIN(w - 48.0f, 460.0f) : (w - 24.0f);
    CGFloat colX = (w - colW) * 0.5f;
    CGFloat deckH = isPad ? 250.0f : 196.0f;
    CGFloat btnSize = isPad ? 124.0f : 104.0f;

    self.deckView.frame = CGRectMake(0, 0, w, deckH);
    self.bezelView.frame = CGRectMake(0, deckH - 1.0f, w, 1.0f);

    // Center LED + status text cleanly
    CGFloat statusBlockW = 110.0f;
    CGFloat statusX = (w - statusBlockW) * 0.5f;
    self.ledDot.frame = CGRectMake(statusX, isPad ? 28.0f : 18.0f, 12.0f, 12.0f);
    self.statusLabel.frame = CGRectMake(statusX + 20.0f, isPad ? 22.0f : 12.0f, 120.0f, 24.0f);
    self.metricsLabel.frame = CGRectMake(colX, isPad ? 56.0f : 40.0f, colW, 18.0f);

    self.powerButton.frame = CGRectMake((w - btnSize) * 0.5f, isPad ? 94.0f : 74.0f, btnSize, btnSize);

    CGFloat cardY = deckH + (isPad ? 28.0f : 16.0f);
    self.nodeCard.frame = CGRectMake(colX, cardY, colW, 78.0f);
    self.badgeContainer.frame = CGRectMake(14.0f, 16.0f, 62.0f, 22.0f);
    self.nodeNameLabel.frame = CGRectMake(86.0f, 15.0f, colW - 102.0f, 24.0f);
    self.nodeAddrLabel.frame = CGRectMake(14.0f, 47.0f, colW - 28.0f, 18.0f);

    CGFloat actY = cardY + 78.0f + (isPad ? 20.0f : 14.0f);
    CGFloat halfW = (colW - 12.0f) * 0.5f;
    self.scanBtn.frame = CGRectMake(colX, actY, halfW, 44.0f);
    self.pingBtn.frame = CGRectMake(colX + halfW + 12.0f, actY, halfW, 44.0f);
}

- (void)viewDidAppear:(BOOL)animated {
    [super viewDidAppear:animated];
    [self updateActiveNodeCard];
    [self refreshDaemonStatus];
    [self.pollTimer invalidate];
    self.pollTimer = [NSTimer scheduledTimerWithTimeInterval:2.0
                                                      target:self
                                                    selector:@selector(refreshDaemonStatus)
                                                    userInfo:nil
                                                     repeats:YES];
}

- (void)viewWillDisappear:(BOOL)animated {
    [super viewWillDisappear:animated];
    [self.pollTimer invalidate];
    self.pollTimer = nil;
}

- (void)updateActiveNodeCard {
    for (UIView *sub in self.badgeContainer.subviews) {
        [sub removeFromSuperview];
    }
    SPNode *active = [[SPNodeStore sharedStore] activeNode];
    if (active) {
        UIView *badge = [SPTheme protocolBadgeForType:active.protocol title:[active protocolBadgeTitle]];
        [self.badgeContainer addSubview:badge];
        self.nodeNameLabel.text = active.name ?: @"未命名节点";
        NSString *rttStr = (active.latencyMs >= 0) ? [NSString stringWithFormat:@" · %ld ms", (long)active.latencyMs] : @"";
        self.nodeAddrLabel.text = [NSString stringWithFormat:@"%@%@", [active summaryLine], rttStr];
    } else {
        UIView *badge = [SPTheme protocolBadgeForType:SPProtocolReality title:@"READY"];
        [self.badgeContainer addSubview:badge];
        self.nodeNameLabel.text = @"未选择节点（直连模式）";
        self.nodeAddrLabel.text = @"支持 VLESS · Reality · Shadowsocks · SSR";
    }
}

- (void)refreshDaemonStatus {
    [[SPDaemonClient sharedClient] fetchStatusWithCompletion:^(BOOL alive, BOOL running, BOOL sysProxy, NSInteger rulesCount, unsigned long long rx, unsigned long long tx) {
        NSString *rttText = (self.lastRttMs >= 0) ? [NSString stringWithFormat:@"%ld ms", (long)self.lastRttMs] : @"-- ms";
        if (!alive) {
            if (self.connState != SPConnectionStateConnecting) {
                self.connState = SPConnectionStateIdle;
            }
            self.metricsLabel.text = @"内核: 未运行   RX: 0 KB   TX: 0 KB";
        } else {
            self.connState = running ? SPConnectionStateConnected : SPConnectionStateIdle;
            self.metricsLabel.text = [NSString stringWithFormat:@"RTT: %@  规则:%ld  RX:%lluK TX:%lluK",
                                      rttText, (long)rulesCount, rx / 1024ULL, tx / 1024ULL];
        }
        [self updateVisualState];
    }];
}

- (void)toggleConnection {
    SPNode *active = [[SPNodeStore sharedStore] activeNode];
    if (self.connState == SPConnectionStateIdle || self.connState == SPConnectionStateError) {
        self.connState = SPConnectionStateConnecting;
        [self updateVisualState];
        [[SPDaemonClient sharedClient] syncNodes:[SPNodeStore sharedStore].nodes completion:^(BOOL synced) {
            [[SPDaemonClient sharedClient] startWithNode:active completion:^(BOOL ok, NSString *err) {
                self.connState = ok ? SPConnectionStateConnected : SPConnectionStateError;
                [self updateVisualState];
                if (!ok && err.length > 0) {
                    UIAlertView *alert = [[UIAlertView alloc] initWithTitle:@"连接失败"
                                                                    message:err
                                                                   delegate:nil
                                                          cancelButtonTitle:@"好"
                                                          otherButtonTitles:nil];
                    [alert show];
                } else {
                    // Auto-enable system HTTP proxy so Safari & apps route right away
                    [[SPDaemonClient sharedClient] setSystemProxyEnabled:YES completion:^(BOOL pOk, NSString *pErr) {
                        [self refreshDaemonStatus];
                    }];
                }
            }];
        }];
    } else if (self.connState == SPConnectionStateConnected) {
        [[SPDaemonClient sharedClient] stopWithCompletion:^(BOOL ok) {
            self.connState = SPConnectionStateIdle;
            [self updateVisualState];
            [self refreshDaemonStatus];
        }];
    }
}

- (void)pingActiveNode {
    SPNode *active = [[SPNodeStore sharedStore] activeNode];
    if (!active) {
        UIAlertView *a = [[UIAlertView alloc] initWithTitle:@"提示"
                                                    message:@"请先在「节点」页添加或选择一个节点。"
                                                   delegate:nil
                                          cancelButtonTitle:@"好"
                                          otherButtonTitles:nil];
        [a show];
        return;
    }

    NSString *mode = [[NSUserDefaults standardUserDefaults] stringForKey:@"SPPingMode"] ?: @"url";
    if ([mode isEqualToString:@"tcp"]) {
        [[SPDaemonClient sharedClient] pingNode:active completion:^(BOOL ok, NSInteger rttMs, NSString *err) {
            if (ok) {
                active.latencyMs = rttMs;
                self.lastRttMs = rttMs;
                [self updateActiveNodeCard];
                [self refreshDaemonStatus];
            } else {
                UIAlertView *a = [[UIAlertView alloc] initWithTitle:@"TCP 测速失败"
                                                            message:(err ?: @"连接超时")
                                                           delegate:nil
                                                  cancelButtonTitle:@"好"
                                                  otherButtonTitles:nil];
                [a show];
            }
        }];
    } else {
        NSString *url = [[NSUserDefaults standardUserDefaults] stringForKey:@"SPPingTestURL"] ?: @"http://www.gstatic.com/generate_204";
        [[SPDaemonClient sharedClient] pingProxyURL:url completion:^(BOOL ok, NSInteger rttMs, NSInteger code, NSString *err) {
            if (ok) {
                active.latencyMs = rttMs;
                self.lastRttMs = rttMs;
                [self updateActiveNodeCard];
                [self refreshDaemonStatus];
                UIAlertView *a = [[UIAlertView alloc] initWithTitle:@"链路测速通过"
                                                            message:[NSString stringWithFormat:@"HTTP %ld · 真实延迟 %ld ms", (long)code, (long)rttMs]
                                                           delegate:nil
                                                  cancelButtonTitle:@"好"
                                                  otherButtonTitles:nil];
                [a show];
            } else {
                UIAlertView *a = [[UIAlertView alloc] initWithTitle:@"链路测速失败"
                                                            message:(err ?: @"节点未连通或超时")
                                                           delegate:nil
                                                  cancelButtonTitle:@"好"
                                                  otherButtonTitles:nil];
                [a show];
            }
        }];
    }
}

- (void)openQRScanner {
    SPQRScanViewController *scanner = [[SPQRScanViewController alloc] init];
    scanner.delegate = self;
    UINavigationController *nav = [[UINavigationController alloc] initWithRootViewController:scanner];
    [self presentViewController:nav animated:YES completion:nil];
}

- (void)qrScannerDidDecodeURI:(NSString *)uri {
    [[SPDaemonClient sharedClient] parseURI:uri completion:^(SPNode *node, NSString *err) {
        if (node) {
            [[SPNodeStore sharedStore] addOrUpdateNode:node];
            [SPNodeStore sharedStore].activeNodeId = node.nodeId;
            [[SPNodeStore sharedStore] save];
            [self updateActiveNodeCard];
            UIAlertView *ok = [[UIAlertView alloc] initWithTitle:@"导入成功"
                                                         message:[NSString stringWithFormat:@"[%@] %@", [node protocolBadgeTitle], node.name]
                                                        delegate:nil
                                               cancelButtonTitle:@"好"
                                               otherButtonTitles:nil];
            [ok show];
        } else {
            UIAlertView *fail = [[UIAlertView alloc] initWithTitle:@"扫码失败"
                                                           message:(err ?: @"无法解析该二维码")
                                                          delegate:nil
                                                 cancelButtonTitle:@"好"
                                                 otherButtonTitles:nil];
            [fail show];
        }
    }];
}

- (void)updateVisualState {
    UIColor *led = [SPTheme ledColorForState:self.connState];
    self.ledDot.backgroundColor = led;
    self.ledDot.layer.shadowColor = led.CGColor;
    self.ledDot.layer.shadowOpacity = (self.connState == SPConnectionStateIdle) ? 0.0f : 0.9f;
    self.ledDot.layer.shadowRadius = 6.0f;
    self.ledDot.layer.shadowOffset = CGSizeZero;

    UIImage *idleImg = [UIImage imageNamed:@"btn_power_idle.png"];
    UIImage *onImg = [UIImage imageNamed:@"btn_power_on.png"];
    switch (self.connState) {
        case SPConnectionStateConnected:
            self.statusLabel.text = @"已连接";
            if (onImg) [self.powerButton setBackgroundImage:onImg forState:UIControlStateNormal];
            break;
        case SPConnectionStateConnecting:
            self.statusLabel.text = @"正在连接…";
            if (idleImg) [self.powerButton setBackgroundImage:idleImg forState:UIControlStateNormal];
            break;
        case SPConnectionStateError:
            self.statusLabel.text = @"连接失败";
            if (idleImg) [self.powerButton setBackgroundImage:idleImg forState:UIControlStateNormal];
            break;
        case SPConnectionStateIdle:
        default:
            self.statusLabel.text = @"未连接";
            if (idleImg) [self.powerButton setBackgroundImage:idleImg forState:UIControlStateNormal];
            break;
    }
}

@end
