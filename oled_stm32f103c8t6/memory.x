/* 芯片的 Flash 和 RAM 在哪、有多大。STM32F103C8T6：64K Flash，20K RAM。
 * 换芯片时按数据手册改这两行。 */
MEMORY
{
  FLASH : ORIGIN = 0x08000000, LENGTH = 64K
  RAM   : ORIGIN = 0x20000000, LENGTH = 20K
}
