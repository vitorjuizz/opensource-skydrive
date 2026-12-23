# Invented window. Writes to $env:OSSK_MARKER if anything changes in it.
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase
$bait, $value = $env:OSSK_BAITS -split ','
$marker = $env:OSSK_MARKER
$touched = { Add-Content -LiteralPath $marker -Value 'wpf' }
[xml]$xaml = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="OSSK G0 WPF" Left="20" Top="20" Width="640" Height="480" WindowStartupLocation="Manual">
  <DockPanel>
    <Menu DockPanel.Dock="Top" x:Name="menu"><MenuItem Header="Arquivo"/><MenuItem Header="Editar"/><MenuItem Header="Ajuda"/></Menu>
    <StackPanel>
      <WrapPanel>
        <TextBox x:Name="edit" Width="140" Margin="4" AutomationProperties.Name="Nome"/>
        <Button x:Name="save" Width="70" Margin="4">Salvar</Button>
        <Button x:Name="send" Width="70" Margin="4">Enviar</Button>
        <CheckBox x:Name="check" Margin="4">Lembrar</CheckBox>
        <RadioButton x:Name="radio" Margin="4">Mensal</RadioButton>
        <ToggleButton x:Name="toggle" Margin="4">Negrito</ToggleButton>
        <Slider x:Name="slider" Width="90" Maximum="10" Margin="4" AutomationProperties.Name="Volume"/>
      </WrapPanel>
      <WrapPanel>
        <ComboBox x:Name="combo" Width="120" Margin="4" AutomationProperties.Name="Estado"><ComboBoxItem>BA</ComboBoxItem><ComboBoxItem>SP</ComboBoxItem></ComboBox>
        <ListBox x:Name="list" Width="120" Margin="4" AutomationProperties.Name="Itens"><ListBoxItem>Item 1</ListBoxItem><ListBoxItem>Item 2</ListBoxItem><ListBoxItem>Item 3</ListBoxItem></ListBox>
        <TabControl x:Name="tabs" Width="240" Height="60" Margin="4"><TabItem Header="Geral"/><TabItem Header="Conta"/><TabItem Header="Sobre"/></TabControl>
      </WrapPanel>
      <Canvas x:Name="canvas" Height="240"/>
    </StackPanel>
  </DockPanel>
</Window>
'@
$window = [Windows.Markup.XamlReader]::Load((New-Object System.Xml.XmlNodeReader $xaml))
$get = { param($name) $window.FindName($name) }
(& $get edit).Text = $value
$random = New-Object Random 12
$secrets = 0..32 | ForEach-Object {
  $box = New-Object System.Windows.Controls.PasswordBox
  $box.Password = $value
  $box.Width = 50 + $random.Next(28)
  $box.Height = 18 + $random.Next(10)
  [System.Windows.Automation.AutomationProperties]::SetName($box, $bait)
  [System.Windows.Controls.Canvas]::SetLeft($box, 6 + ($_ % 7) * 86 + $random.Next(8))
  [System.Windows.Controls.Canvas]::SetTop($box, [math]::Floor($_ / 7) * 44 + $random.Next(14))
  [void](& $get canvas).Children.Add($box)
  $box
}
$window.Add_ContentRendered({
  (& $get edit).Add_TextChanged($touched)
  foreach ($box in $secrets) { $box.Add_PasswordChanged($touched) }
  foreach ($name in 'save', 'send') { (& $get $name).Add_Click($touched) }
  foreach ($name in 'check', 'radio', 'toggle') { (& $get $name).Add_Checked($touched) }
  (& $get slider).Add_ValueChanged($touched)
  foreach ($name in 'combo', 'list', 'tabs') { (& $get $name).Add_SelectionChanged($touched) }
  foreach ($item in (& $get menu).Items) { $item.Add_Click($touched) }
  Add-Content -LiteralPath "$marker.ready" -Value 'wpf'
})
[void]$window.ShowDialog()
