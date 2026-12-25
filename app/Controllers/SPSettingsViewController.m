#import "SPSettingsViewController.h"
#import "../Services/SPDaemonClient.h"
#import "../Theme/SPTheme.h"

NSString *const kSPPrefPingMode = @"SPPingMode";       // @"url" (default) or @"tcp"
NSString *const kSPPrefPingURL  = @"SPPingTestURL";    // default http://www.gstatic.com/generate_204

@interface SPSettingsViewController () <UIAlertViewDelegate>
@property (nonatomic, strong) UISwitch *sysProxySwitch;
@property (nonatomic, assign) BOOL daemonAlive;
@property (nonatomic, assign) NSInteger rulesCount;
@end

@implementation SPSettingsViewController

- (void)viewDidLoad {
    [super viewDidLoad];
    self.title = @"设置";
    self.tableView.backgroundView = nil;
    self.tableView.backgroundColor = [SPTheme pinstripeBackgroundColor];

    self.sysProxySwitch = [[UISwitch alloc] init];
    [self.sysProxySwitch addTarget:self action:@selector(sysProxyToggled:) forControlEvents:UIControlEventValueChanged];
}

- (void)viewWillAppear:(BOOL)animated {
    [super viewWillAppear:animated];
    [[SPDaemonClient sharedClient] fetchStatusWithCompletion:^(BOOL alive, BOOL running, BOOL sysProxy, NSInteger rulesCount, unsigned long long rx, unsigned long long tx) {
        self.daemonAlive = alive;
        self.rulesCount = rulesCount;
        self.sysProxySwitch.on = sysProxy;
        [self.tableView reloadData];
    }];
}

- (void)sysProxyToggled:(UISwitch *)sender {
    [[SPDaemonClient sharedClient] setSystemProxyEnabled:sender.on completion:^(BOOL ok, NSString *err) {
        if (!ok) {
            sender.on = !sender.on;
            UIAlertView *a = [[UIAlertView alloc] initWithTitle:@"代理切换失败"
                                                        message:(err ?: @"内核未响应")
                                                       delegate:nil
                                              cancelButtonTitle:@"好"
                                              otherButtonTitles:nil];
            [a show];
        }
    }];
}

- (NSString *)currentPingMode {
    NSString *m = [[NSUserDefaults standardUserDefaults] stringForKey:kSPPrefPingMode];
    return m.length ? m : @"url";
}

- (NSString *)currentPingURL {
    NSString *u = [[NSUserDefaults standardUserDefaults] stringForKey:kSPPrefPingURL];
    return u.length ? u : @"http://www.gstatic.com/generate_204";
}

- (NSInteger)numberOfSectionsInTableView:(UITableView *)tableView {
    return 4;
}

- (NSInteger)tableView:(UITableView *)tableView numberOfRowsInSection:(NSInteger)section {
    if (section == 0) return 1; // Only implemented system HTTP proxy switch
    if (section == 1) return 2; // Ping mode + Ping URL
    if (section == 2) return 3; // Local ports
    return 3;                   // Diagnostics & about
}

- (NSString *)tableView:(UITableView *)tableView titleForHeaderInSection:(NSInteger)section {
    if (section == 0) return @"代理模式";
    if (section == 1) return @"延迟测试";
    if (section == 2) return @"本地端口";
    return @"诊断与关于";
}

- (NSString *)tableView:(UITableView *)tableView titleForFooterInSection:(NSInteger)section {
    if (section == 0) return @"开启后 Safari 与系统 App 将自动通过 127.0.0.1:7890 按分组分流。";
    if (section == 1) return @"「链路真实延迟」会实际经过节点访问测速地址，直接验证节点是否可用。";
    return nil;
}

- (UITableViewCell *)tableView:(UITableView *)tableView cellForRowAtIndexPath:(NSIndexPath *)indexPath {
    static NSString *cellId = @"SPSettingCell";
    UITableViewCell *cell = [tableView dequeueReusableCellWithIdentifier:cellId];
    if (!cell) {
        cell = [[UITableViewCell alloc] initWithStyle:UITableViewCellStyleValue1 reuseIdentifier:cellId];
        cell.textLabel.font = [SPTheme bodyFontOfSize:15.0f];
        cell.detailTextLabel.font = [SPTheme bodyFontOfSize:13.0f];
    }
    cell.accessoryView = nil;
    cell.accessoryType = UITableViewCellAccessoryNone;
    cell.selectionStyle = UITableViewCellSelectionStyleNone;
    cell.detailTextLabel.text = nil;

    if (indexPath.section == 0) {
        cell.textLabel.text = @"自动系统 HTTP 代理";
        cell.accessoryView = self.sysProxySwitch;
    } else if (indexPath.section == 1) {
        cell.selectionStyle = UITableViewCellSelectionStyleBlue;
        if (indexPath.row == 0) {
            cell.textLabel.text = @"测试方式";
            cell.detailTextLabel.text = [[self currentPingMode] isEqualToString:@"tcp"] ? @"TCP RTT" : @"链路真实延迟";
            cell.accessoryType = UITableViewCellAccessoryDisclosureIndicator;
        } else {
            cell.textLabel.text = @"测速地址";
            cell.detailTextLabel.text = [self currentPingURL];
            cell.accessoryType = UITableViewCellAccessoryDisclosureIndicator;
        }
    } else if (indexPath.section == 2) {
        NSArray *titles = @[@"HTTP 端口", @"SOCKS5 端口", @"控制接口"];
        NSArray *values = @[@"127.0.0.1:7890", @"127.0.0.1:7891", @"127.0.0.1:19090"];
        cell.textLabel.text = titles[indexPath.row];
        cell.detailTextLabel.text = values[indexPath.row];
    } else {
        if (indexPath.row == 0) {
            cell.textLabel.text = @"后台内核状态";
            cell.detailTextLabel.text = self.daemonAlive
                ? [NSString stringWithFormat:@"在线 (%ld 条规则)", (long)self.rulesCount]
                : @"未运行";
        } else if (indexPath.row == 1) {
            cell.textLabel.text = @"支持协议";
            cell.detailTextLabel.text = @"VLESS / Reality / SS / SSR";
        } else {
            cell.textLabel.text = @"版本";
            cell.detailTextLabel.text = @"2.1.3";
        }
    }
    return cell;
}

- (void)tableView:(UITableView *)tableView didSelectRowAtIndexPath:(NSIndexPath *)indexPath {
    [tableView deselectRowAtIndexPath:indexPath animated:YES];
    if (indexPath.section != 1) return;

    if (indexPath.row == 0) {
        NSString *next = [[self currentPingMode] isEqualToString:@"tcp"] ? @"url" : @"tcp";
        [[NSUserDefaults standardUserDefaults] setObject:next forKey:kSPPrefPingMode];
        [[NSUserDefaults standardUserDefaults] synchronize];
        [tableView reloadRowsAtIndexPaths:@[indexPath] withRowAnimation:UITableViewRowAnimationNone];
    } else {
        UIAlertView *alert = [[UIAlertView alloc] initWithTitle:@"修改测速地址"
                                                        message:@"例如 http://www.gstatic.com/generate_204 或 http://cp.cloudflare.com/generate_204"
                                                       delegate:self
                                              cancelButtonTitle:@"取消"
                                              otherButtonTitles:@"保存", nil];
        alert.alertViewStyle = UIAlertViewStylePlainTextInput;
        [alert textFieldAtIndex:0].text = [self currentPingURL];
        [alert show];
    }
}

- (void)alertView:(UIAlertView *)alertView clickedButtonAtIndex:(NSInteger)buttonIndex {
    if (buttonIndex == 1) {
        NSString *url = [alertView textFieldAtIndex:0].text;
        if (url.length > 0) {
            [[NSUserDefaults standardUserDefaults] setObject:url forKey:kSPPrefPingURL];
            [[NSUserDefaults standardUserDefaults] synchronize];
            [self.tableView reloadData];
        }
    }
}

@end
