#import "SPNodeEditViewController.h"
#import "../Models/SPNodeStore.h"
#import "../Theme/SPTheme.h"

@interface SPNodeEditViewController () <UITextFieldDelegate>
@property (nonatomic, strong) UISegmentedControl *protocolControl;
@property (nonatomic, strong) NSMutableDictionary *values;
@end

@implementation SPNodeEditViewController

- (void)viewDidLoad {
    [super viewDidLoad];
    self.title = self.node ? @"编辑节点" : @"新建节点";
    self.tableView.backgroundView = nil;
    self.tableView.backgroundColor = [SPTheme pinstripeBackgroundColor];
    self.values = [NSMutableDictionary dictionary];

    if (!self.node) {
        self.node = [[SPNode alloc] init];
        self.node.protocol = SPProtocolReality;
        self.node.port = 443;
        self.node.fingerprint = @"chrome";
        self.node.method = @"chacha20-ietf-poly1305";
    }
    [self loadValuesFromNode];

    self.navigationItem.rightBarButtonItem = [[UIBarButtonItem alloc]
        initWithBarButtonSystemItem:UIBarButtonSystemItemSave
                             target:self
                             action:@selector(saveNode)];

    self.protocolControl = [[UISegmentedControl alloc] initWithItems:@[@"VLESS", @"Reality", @"SS", @"SSR"]];
    self.protocolControl.segmentedControlStyle = UISegmentedControlStyleBar;
    self.protocolControl.selectedSegmentIndex = self.node.protocol;
    self.protocolControl.frame = CGRectMake(12.0f, 10.0f, self.view.bounds.size.width - 24.0f, 30.0f);
    self.protocolControl.autoresizingMask = UIViewAutoresizingFlexibleWidth;
    [self.protocolControl addTarget:self action:@selector(protocolChanged:) forControlEvents:UIControlEventValueChanged];

    UIView *header = [[UIView alloc] initWithFrame:CGRectMake(0, 0, self.view.bounds.size.width, 50.0f)];
    [header addSubview:self.protocolControl];
    self.tableView.tableHeaderView = header;
}

- (void)loadValuesFromNode {
    self.values[@"name"] = self.node.name ?: @"";
    self.values[@"host"] = self.node.host ?: @"";
    self.values[@"port"] = self.node.port > 0 ? [NSString stringWithFormat:@"%ld", (long)self.node.port] : @"443";
    self.values[@"uuid"] = self.node.uuid ?: @"";
    self.values[@"sni"] = self.node.sni ?: @"";
    self.values[@"pbk"] = self.node.publicKey ?: @"";
    self.values[@"sid"] = self.node.shortId ?: @"";
    self.values[@"fp"] = self.node.fingerprint ?: @"chrome";
    self.values[@"method"] = self.node.method ?: @"chacha20-ietf-poly1305";
    self.values[@"password"] = self.node.password ?: @"";
    self.values[@"ssr_protocol"] = self.node.ssrProtocol ?: @"origin";
    self.values[@"ssr_obfs"] = self.node.ssrObfs ?: @"plain";
}

- (void)protocolChanged:(UISegmentedControl *)sender {
    [self.view endEditing:YES];
    self.node.protocol = (SPProtocolType)sender.selectedSegmentIndex;
    [self.tableView reloadData];
}

- (NSArray *)fieldSpecs {
    switch (self.node.protocol) {
        case SPProtocolVLESS:
            return @[
                @[@"name", @"备注"],
                @[@"host", @"服务器"],
                @[@"port", @"端口"],
                @[@"uuid", @"UUID"],
                @[@"sni", @"SNI"]
            ];
        case SPProtocolReality:
            return @[
                @[@"name", @"备注"],
                @[@"host", @"服务器"],
                @[@"port", @"端口"],
                @[@"uuid", @"UUID"],
                @[@"sni", @"SNI"],
                @[@"pbk", @"Public Key"],
                @[@"sid", @"Short ID"],
                @[@"fp", @"Fingerprint"]
            ];
        case SPProtocolShadowsocks:
            return @[
                @[@"name", @"备注"],
                @[@"host", @"服务器"],
                @[@"port", @"端口"],
                @[@"method", @"加密方法"],
                @[@"password", @"密码"]
            ];
        case SPProtocolShadowsocksR:
            return @[
                @[@"name", @"备注"],
                @[@"host", @"服务器"],
                @[@"port", @"端口"],
                @[@"method", @"加密方法"],
                @[@"password", @"密码"],
                @[@"ssr_protocol", @"协议"],
                @[@"ssr_obfs", @"混淆"]
            ];
    }
    return @[];
}

- (void)fieldEdited:(UITextField *)tf {
    NSArray *specs = [self fieldSpecs];
    if (tf.tag >= 0 && (NSUInteger)tf.tag < specs.count) {
        NSString *key = specs[tf.tag][0];
        self.values[key] = tf.text ?: @"";
    }
}

- (BOOL)textFieldShouldReturn:(UITextField *)textField {
    [textField resignFirstResponder];
    return YES;
}

- (void)saveNode {
    [self.view endEditing:YES];
    NSString *host = self.values[@"host"];
    NSInteger port = [self.values[@"port"] integerValue];
    if (!host.length || port <= 0 || port > 65535) {
        UIAlertView *a = [[UIAlertView alloc] initWithTitle:@"参数无效"
                                                    message:@"请填写合法的服务器地址与端口（1-65535）。"
                                                   delegate:nil
                                          cancelButtonTitle:@"好"
                                          otherButtonTitles:nil];
        [a show];
        return;
    }

    self.node.name = [self.values[@"name"] length] ? self.values[@"name"] : host;
    self.node.host = host;
    self.node.port = port;
    self.node.uuid = self.values[@"uuid"];
    self.node.sni = self.values[@"sni"];
    self.node.publicKey = self.values[@"pbk"];
    self.node.shortId = self.values[@"sid"];
    self.node.fingerprint = self.values[@"fp"];
    self.node.method = self.values[@"method"];
    self.node.password = self.values[@"password"];
    self.node.ssrProtocol = self.values[@"ssr_protocol"];
    self.node.ssrObfs = self.values[@"ssr_obfs"];
    if (self.node.protocol == SPProtocolReality) {
        self.node.security = @"reality";
    }

    [[SPNodeStore sharedStore] addOrUpdateNode:self.node];
    [self.navigationController popViewControllerAnimated:YES];
}

- (NSInteger)tableView:(UITableView *)tableView numberOfRowsInSection:(NSInteger)section {
    return [self fieldSpecs].count;
}

- (UITableViewCell *)tableView:(UITableView *)tableView cellForRowAtIndexPath:(NSIndexPath *)indexPath {
    static NSString *cellId = @"SPEditCell";
    UITableViewCell *cell = [tableView dequeueReusableCellWithIdentifier:cellId];
    UITextField *tf = nil;
    if (!cell) {
        cell = [[UITableViewCell alloc] initWithStyle:UITableViewCellStyleDefault reuseIdentifier:cellId];
        cell.selectionStyle = UITableViewCellSelectionStyleNone;
        cell.textLabel.font = [SPTheme titleFontOfSize:13.0f];
        cell.textLabel.textColor = [SPTheme primaryTextColor];

        tf = [[UITextField alloc] initWithFrame:CGRectMake(112.0f, 9.0f, tableView.bounds.size.width - 138.0f, 26.0f)];
        tf.tag = 900;
        tf.font = [SPTheme bodyFontOfSize:14.0f];
        tf.autocorrectionType = UITextAutocorrectionTypeNo;
        tf.autocapitalizationType = UITextAutocapitalizationTypeNone;
        tf.clearButtonMode = UITextFieldViewModeWhileEditing;
        tf.returnKeyType = UIReturnKeyDone;
        tf.delegate = self;
        tf.autoresizingMask = UIViewAutoresizingFlexibleWidth;
        [tf addTarget:self action:@selector(fieldEdited:) forControlEvents:UIControlEventEditingChanged];
        [cell.contentView addSubview:tf];
    } else {
        for (UIView *v in cell.contentView.subviews) {
            if ([v isKindOfClass:[UITextField class]]) {
                tf = (UITextField *)v;
                break;
            }
        }
    }

    NSArray *spec = [self fieldSpecs][indexPath.row];
    NSString *key = spec[0];
    cell.textLabel.text = spec[1];
    tf.tag = indexPath.row;
    tf.text = self.values[key] ?: @"";
    tf.placeholder = spec[1];
    tf.keyboardType = [key isEqualToString:@"port"] ? UIKeyboardTypeNumberPad : UIKeyboardTypeASCIICapable;
    tf.secureTextEntry = [key isEqualToString:@"password"];
    return cell;
}

@end
