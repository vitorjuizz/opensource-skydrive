# Invented window for the live test. Writes to $Marker if anything changes in it.
param([string]$Title, [string]$Marker)
Add-Type -AssemblyName System.Windows.Forms
$form = New-Object System.Windows.Forms.Form
$form.Text = $Title
$form.Width = 420
$form.Height = 260
$touched = { Add-Content -Path $Marker -Value 'touched' }
$name = New-Object System.Windows.Forms.TextBox
$name.AccessibleName = 'Nome'
$name.Text = 'conteudo-isca'
$name.SetBounds(20, 20, 200, 24)
$password = New-Object System.Windows.Forms.TextBox
$password.AccessibleName = 'rotulo-isca'
$password.UseSystemPasswordChar = $true
$password.Text = 'segredo-isca'
$password.SetBounds(20, 60, 200, 24)
$save = New-Object System.Windows.Forms.Button
$save.Text = 'Salvar'
$save.SetBounds(20, 100, 100, 30)
$name.Add_TextChanged($touched)
$password.Add_TextChanged($touched)
$save.Add_Click($touched)
$form.Controls.AddRange(@($name, $password, $save))
$timer = New-Object System.Windows.Forms.Timer
$timer.Interval = 90000
$timer.Add_Tick({ $form.Close() })
$timer.Start()
[System.Windows.Forms.Application]::Run($form)
